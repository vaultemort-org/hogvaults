import { useEffect, useRef, useState, type PointerEvent } from "react";
import { parseMetadataKey, shortId, splitSecretPath, type QueuedChange } from "./api";

const BLOCK_HEIGHT = 64;
const BLOCK_GAP = 8;
const SLOT_STEP = BLOCK_HEIGHT + BLOCK_GAP;
const FLOOR_PADDING = 14;
const GRAVITY = 2800;
const RESTITUTION = 0.28;
const MAX_THROW_SPEED = 1400;
const MIN_BOUNCE_SPEED = 100;
const LIFT_BOOST_THRESHOLD = 180;
const DRAG_SAMPLE_MAX_AGE_MS = 50;

// The well's 16px side insets leave room for 12px of travel plus the tilted corners.
const SIDE_TRAVEL = 12;
const MAX_TILT = 3 * Math.PI / 180;

const FALL_STAGGER_MS = 70;
const FALL_MS = 1100;

export function celebrationDurationMs(count: number): number {
  if (count <= 0) {
    return 0;
  }
  return (count - 1) * FALL_STAGGER_MS + FALL_MS;
}

type Body = {
  height: number;
  vy: number;
  sway: number;
};

type Drag = {
  uid: string;
  pointerId: number;
  originX: number;
  targetSway: number;
  originY: number;
  startHeight: number;
  targetHeight: number;
  speed: number;
  sampleTime: number;
  released: boolean;
};

type QueueSidebarProps = {
  queue: QueuedChange[];
  labels: Record<string, string>;
  stale: boolean;
  busy: boolean;
  publishing: boolean;
  celebratingUids: ReadonlySet<string>;
  onRemove: (uid: string) => void;
  onClear: () => void;
  onApprove: () => void;
};

function middleEllipsis(text: string, maxLen: number): string {
  if (text.length <= maxLen) {
    return text;
  }
  const keepStart = Math.floor((maxLen - 1) * 0.4);
  const keepEnd = maxLen - 1 - keepStart;
  return `${text.slice(0, keepStart)}…${text.slice(text.length - keepEnd)}`;
}

function clamp(value: number, limit: number): number {
  return Math.max(-limit, Math.min(limit, value));
}

export function describeChange(item: QueuedChange, labels: Record<string, string>): {
  badge: string;
  title: string;
  subtitle: string;
  fullTitle: string;
} {
  if (item.type === "set") {
    const { directoryPath, name } = splitSecretPath(item.path);
    const badge = item.color === "add" ? "+" : "~";
    return {
      badge,
      title: name,
      subtitle: middleEllipsis(directoryPath, 28),
      fullTitle: item.path,
    };
  }

  if (item.type === "delete") {
    const { directoryPath, name } = splitSecretPath(item.path);
    return {
      badge: "−",
      title: name,
      subtitle: middleEllipsis(directoryPath, 28),
      fullTitle: item.path,
    };
  }

  if (item.type === "set_metadata" || item.type === "remove_metadata") {
    const isRemove = item.type === "remove_metadata";
    let badge = "~";
    if (isRemove) {
      badge = "−";
    }

    const parsed = parseMetadataKey(item.key);
    if (parsed.kind === "member_label") {
      let title = "Remove label";
      if (item.type === "set_metadata") {
        title = `Label: ${item.value}`;
      }

      return {
        badge,
        title,
        subtitle: shortId(parsed.id),
        fullTitle: `${title} → ${parsed.id}`,
      };
    }

    if (parsed.kind === "member_field") {
      let title = `Remove ${parsed.field}`;
      if (item.type === "set_metadata") {
        title = `Metadata: ${parsed.field}`;
      }

      return {
        badge,
        title,
        subtitle: shortId(parsed.id),
        fullTitle: `${title} → ${parsed.id}`,
      };
    }

    if (parsed.kind === "secret_field") {
      const { directoryPath, name } = splitSecretPath(parsed.path);
      let title = `Remove ${parsed.field}: ${name}`;
      if (item.type === "set_metadata") {
        title = `${parsed.field[0].toUpperCase()}${parsed.field.slice(1)}: ${name}`;
      }

      return {
        badge,
        title,
        subtitle: middleEllipsis(directoryPath, 28),
        fullTitle: `${title} (${parsed.path})`,
      };
    }

    let title = "Remove metadata";
    if (item.type === "set_metadata") {
      title = "Set metadata";
    }

    return {
      badge,
      title,
      subtitle: middleEllipsis(item.key, 28),
      fullTitle: `${title}: ${item.key}`,
    };
  }

  let memberLabel = shortId(item.id);
  if (labels[item.id]) {
    memberLabel = labels[item.id];
  }

  const shortPath = middleEllipsis(item.path, 24);
  if (item.type === "add_member") {
    return {
      badge: "+",
      title: `Grant ${memberLabel}`,
      subtitle: shortPath,
      fullTitle: `${item.path} → ${item.id}`,
    };
  }

  return {
    badge: "−",
    title: `Revoke ${memberLabel}`,
    subtitle: shortPath,
    fullTitle: `${item.path} → ${item.id}`,
  };
}

function PhysicsStack({
  queue,
  labels,
  celebratingUids,
  disabled,
  onRemove,
}: {
  queue: QueuedChange[];
  labels: Record<string, string>;
  celebratingUids: ReadonlySet<string>;
  disabled: boolean;
  onRemove: (uid: string) => void;
}) {
  const bodiesRef = useRef<Map<string, Body>>(new Map());
  const nodesRef = useRef<Map<string, HTMLDivElement>>(new Map());
  const wellRef = useRef<HTMLDivElement>(null);
  const celebrateStartRef = useRef<number | null>(null);
  const fallOrigins = useRef(new Map<string, number>());
  const dragRef = useRef<Drag | null>(null);
  const frameRef = useRef(0);
  const lastFrameRef = useRef(0);
  const startLoopRef = useRef<() => void>(() => {});
  const isCelebrating = celebratingUids.size > 0;
  const minWellHeight = Math.max(240, queue.length * SLOT_STEP + FLOOR_PADDING * 2);

  useEffect(() => {
    const bodies = bodiesRef.current;
    const activeIds = new Set(queue.map((item) => item.uid));

    if (dragRef.current && !activeIds.has(dragRef.current.uid)) dragRef.current = null;
    for (const id of Array.from(bodies.keys())) {
      if (!activeIds.has(id)) {
        bodies.delete(id);
      }
    }

    const measuredHeight = wellRef.current?.clientHeight ?? minWellHeight;
    for (let index = 0; index < queue.length; index += 1) {
      const item = queue[index];
      const existing = bodies.get(item.uid);
      const targetHeight = FLOOR_PADDING + index * SLOT_STEP;

      if (!existing) {
        bodies.set(item.uid, {
          height: Math.max(measuredHeight, targetHeight + 160),
          vy: -160,
          sway: 0,
        });
      }
    }
  }, [queue, minWellHeight]);

  useEffect(() => {
    if (isCelebrating) {
      celebrateStartRef.current = performance.now();
      fallOrigins.current = new Map(Array.from(bodiesRef.current, ([uid, body]) => [uid, body.height]));
      dragRef.current = null;
    } else {
      celebrateStartRef.current = null;
    }
  }, [isCelebrating]);

  useEffect(() => {
    function step(now: number) {
      const dt = Math.min(0.032, (now - lastFrameRef.current) / 1000);
      lastFrameRef.current = now;

      const bodies = bodiesRef.current;
      const drag = dragRef.current;
      let anyActive = isCelebrating || drag !== null;
      let support: Body | undefined;
      // Limit the extra height of a tilted block to the gap between stack positions.
      const wellWidth = wellRef.current?.clientWidth ?? 1;
      const tiltLimit = Math.min(MAX_TILT, BLOCK_GAP / Math.max(1, wellWidth));
      const follow = 1 - Math.exp(-18 * dt);

      for (let index = 0; index < queue.length; index += 1) {
        const item = queue[index];
        const body = bodies.get(item.uid);
        const node = nodesRef.current.get(item.uid);
        if (!body || !node) {
          continue;
        }

        const slotHeight = FLOOR_PADDING + index * SLOT_STEP;
        const isPublished = celebratingUids.has(item.uid) && celebrateStartRef.current !== null;

        let targetSway = 0;
        if (isPublished) {
          const fallStartsAt = index * FALL_STAGGER_MS;
          if (now - celebrateStartRef.current! >= fallStartsAt) {
            const elapsed = now - celebrateStartRef.current! - fallStartsAt;
            const distance = Math.max(window.innerHeight + minWellHeight + BLOCK_HEIGHT, 0.5 * GRAVITY * (FALL_MS / 1000) ** 2);
            body.height = (fallOrigins.current.get(item.uid) ?? slotHeight) - distance * (elapsed / FALL_MS) ** 2;
          }
        } else {
          // Published blocks fall through the floor without carrying newer changes with them.
          const supportHeight = support ? support.height + SLOT_STEP : FLOOR_PADDING;
          const supportSpeed = support?.vy ?? 0;

          if (drag?.uid === item.uid) {
            targetSway = drag.targetSway;
            const height = Math.max(supportHeight, drag.targetHeight);
            const moving = now - drag.sampleTime < DRAG_SAMPLE_MAX_AGE_MS && height === drag.targetHeight;
            body.vy = moving ? drag.speed : 0;
            body.height = height;
          } else {
            body.vy -= GRAVITY * dt;
            body.height += body.vy * dt;
            if (body.height <= supportHeight) {
              // Transfer momentum only on contact; separated blocks fall freely.
              const impact = supportSpeed - body.vy;
              targetSway = (support?.sway ?? 0) * 0.65;
              body.height = supportHeight;
              body.vy = supportSpeed;
              if (impact > MIN_BOUNCE_SPEED) {
                const liftedByPointer = index > 0 && queue[index - 1].uid === drag?.uid;
                const liftBoost = liftedByPointer ? Math.max(0, supportSpeed - LIFT_BOOST_THRESHOLD) : 0;
                body.vy = Math.min(MAX_THROW_SPEED, supportSpeed + impact * RESTITUTION + liftBoost);
              }
            }
          }
          support = body;
          if (body.vy !== 0 || body.height > supportHeight) anyActive = true;
        }
        body.sway += (targetSway - body.sway) * follow;
        if (Math.abs(body.sway - targetSway) < 0.001) body.sway = targetSway;
        if (body.sway !== targetSway) anyActive = true;
        const x = body.sway * SIDE_TRAVEL;
        node.style.transform = `translate(${x.toFixed(2)}px, ${(-body.height).toFixed(1)}px) rotate(${body.sway * tiltLimit}rad)`;
      }

      if (drag?.released) dragRef.current = null;
      if (anyActive) {
        frameRef.current = requestAnimationFrame(step);
      } else {
        frameRef.current = 0;
      }
    }

    startLoopRef.current = () => {
      if (frameRef.current === 0) {
        lastFrameRef.current = performance.now();
        frameRef.current = requestAnimationFrame(step);
      }
    };
    startLoopRef.current();

    return () => {
      cancelAnimationFrame(frameRef.current);
      frameRef.current = 0;
    };
  }, [queue, celebratingUids, isCelebrating, minWellHeight]);

  function handlePointerDown(event: PointerEvent<HTMLDivElement>, uid: string) {
    const target = event.target as Element;
    const startedOnButton = target.closest("button") !== null;
    if (event.pointerType === "touch" && !target.closest(".queue-drag-handle")) {
      return;
    }
    if (disabled || isCelebrating || startedOnButton || dragRef.current || event.button !== 0) {
      return;
    }

    const body = bodiesRef.current.get(uid);
    if (!body) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    dragRef.current = {
      uid,
      pointerId: event.pointerId,
      originX: event.clientX - body.sway * SIDE_TRAVEL,
      targetSway: body.sway,
      originY: event.clientY,
      startHeight: body.height,
      targetHeight: body.height,
      speed: 0,
      sampleTime: event.timeStamp,
      released: false,
    };
    startLoopRef.current();
  }

  function handlePointerMove(event: PointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) {
      return;
    }

    drag.targetSway = clamp((event.clientX - drag.originX) / SIDE_TRAVEL, 1);
    const height = drag.startHeight + drag.originY - event.clientY;
    const seconds = Math.max(0.001, (event.timeStamp - drag.sampleTime) / 1000);
    drag.speed = clamp((height - drag.targetHeight) / seconds, MAX_THROW_SPEED);
    drag.sampleTime = event.timeStamp;
    drag.targetHeight = height;
  }

  function handlePointerUp(event: PointerEvent<HTMLDivElement>) {
    const drag = dragRef.current;
    if (!drag || drag.pointerId !== event.pointerId) {
      return;
    }

    drag.released = true;
    startLoopRef.current();
  }

  if (queue.length === 0) {
    return (
      <div className="queue-empty">
        <p className="muted">No queued changes.</p>
      </div>
    );
  }

  return (
    <div ref={wellRef} className="physics-well" style={{ minHeight: `${minWellHeight}px` }}>
      {queue.map((item, index) => {
        const info = describeChange(item, labels);
        return (
          <div
            key={item.uid}
            ref={(el) => {
              if (el) {
                nodesRef.current.set(item.uid, el);
              } else {
                nodesRef.current.delete(item.uid);
              }
            }}
            className={`queue-block block-${item.color}`}
            style={{ height: `${BLOCK_HEIGHT}px` }}
            title={info.fullTitle}
            onPointerDown={(event) => handlePointerDown(event, item.uid)}
            onPointerMove={handlePointerMove}
            onPointerUp={handlePointerUp}
            onPointerCancel={handlePointerUp}
            onLostPointerCapture={handlePointerUp}
          >
            <span className="queue-order queue-drag-handle" title="Drag Change" aria-hidden="true">{index + 1}</span>
            <span className="queue-badge" aria-hidden="true">{info.badge}</span>
            <div className="queue-block-text">
              <code className="queue-block-title">{info.title}</code>
              <code className="queue-block-sub">{info.subtitle}</code>
            </div>
            <button
              type="button"
              className="queue-block-remove"
              aria-label={`Remove Queued Change for ${info.fullTitle}`}
              disabled={disabled || celebratingUids.has(item.uid)}
              onClick={() => onRemove(item.uid)}
            >
              ×
            </button>
          </div>
        );
      })}
    </div>
  );
}

export function QueueSidebar({
  queue,
  labels,
  stale,
  busy,
  publishing,
  celebratingUids,
  onRemove,
  onClear,
  onApprove,
}: QueueSidebarProps) {
  const [mobileOpen, setMobileOpen] = useState(false);
  const isCelebrating = celebratingUids.size > 0;
  const [isMobile, setIsMobile] = useState(() =>
    window.matchMedia("(max-width: 960px)").matches,
  );

  useEffect(() => {
    const media = window.matchMedia("(max-width: 960px)");
    function handleChange(event: MediaQueryListEvent) {
      setIsMobile(event.matches);
    }
    media.addEventListener("change", handleChange);
    return () => media.removeEventListener("change", handleChange);
  }, []);

  const panelContent = (
    <>
      <div className="queue-header">
        <div className="queue-header-title">
          <h2>Changes Queue</h2>
          {queue.length > 0 && <span className="count-pill">{queue.length}</span>}
        </div>
        {queue.length > 0 && (
          <button
            type="button"
            className="ghost-btn"
            disabled={busy || isCelebrating}
            onClick={onClear}
          >
            Clear Queue
          </button>
        )}
      </div>

      <div className="queue-scroll">
        <PhysicsStack
          queue={queue}
          labels={labels}
          celebratingUids={celebratingUids}
          disabled={busy}
          onRemove={onRemove}
        />
      </div>

      <div className="queue-footer">
        <button
          type="button"
          className="primary approve-btn"
          disabled={queue.length === 0 || stale || busy || isCelebrating}
          onClick={onApprove}
        >
          {publishing ? "Publishing…" : "Approve & Publish"}
        </button>
        {stale && queue.length > 0 && (
          <p className="queue-stale-note">
            Newer vault arrived. Clear Queue or Reload Latest.
          </p>
        )}
      </div>
    </>
  );

  if (!isMobile) {
    return (
      <aside
        className={isCelebrating ? "queue-sidebar publishing" : "queue-sidebar"}
        aria-label="Changes queue"
      >
        {panelContent}
      </aside>
    );
  }

  return (
    <>
      <div className="mobile-queue-bar">
        <div className="mobile-queue-summary">
          <span className="count-pill">{queue.length}</span>
          <span>{queue.length === 1 ? "1 queued change" : `${queue.length} queued changes`}</span>
        </div>
        <div className="mobile-queue-actions">
          {queue.length > 0 && (
            <button
              type="button"
              className="ghost-btn"
              disabled={busy || isCelebrating}
              onClick={onClear}
            >
              Clear
            </button>
          )}
          <button type="button" className="primary" onClick={() => setMobileOpen(true)}>
            Review
          </button>
        </div>
      </div>

      {mobileOpen && (
        <div
          className="mobile-drawer-backdrop"
          onClick={() => {
            if (!isCelebrating) {
              setMobileOpen(false);
            }
          }}
        >
          <div
            className={isCelebrating ? "mobile-drawer publishing" : "mobile-drawer"}
            onClick={(event) => event.stopPropagation()}
          >
            <div className="mobile-drawer-handle" />
            {panelContent}
          </div>
        </div>
      )}
    </>
  );
}
