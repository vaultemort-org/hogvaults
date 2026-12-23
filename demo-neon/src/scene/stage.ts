import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { AppId, IdentityId } from "../data/topology";
import { STUDIO_BG } from "./materials";

export type PickResult =
  | { kind: "machine"; machineId: string; appId: AppId }
  | { kind: "app"; appId: AppId }
  | { kind: "special"; identity: IdentityId };

export type StageHandle = {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  renderer: THREE.WebGLRenderer;
  controls: OrbitControls;
  setCameraGoal: (position: [number, number, number], target: [number, number, number]) => void;
  updateCameraTransition: (dt: number) => void;
  projectToScreen: (worldPos: THREE.Vector3) => { x: number; y: number; visible: boolean };
  attachPointer: (
    pickables: THREE.Object3D[],
    onHover: (result: PickResult | null, clientX: number, clientY: number) => void,
    onClick: (result: PickResult | null, clientX: number, clientY: number) => void,
  ) => void;
  resize: () => void;
};

export function createStage(container: HTMLElement): StageHandle {
  const scene = new THREE.Scene();
  scene.background = new THREE.Color(STUDIO_BG);
  scene.fog = new THREE.FogExp2(STUDIO_BG, 0.017);

  const width = container.clientWidth || window.innerWidth;
  const height = container.clientHeight || window.innerHeight;

  const camera = new THREE.PerspectiveCamera(40, width / height, 0.1, 140);
  camera.position.set(-0.8, 14.4, 16.4);

  const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: "high-performance" });
  renderer.setSize(width, height);
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = THREE.PCFSoftShadowMap;
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.toneMappingExposure = 1.06;
  container.appendChild(renderer.domElement);

  setupStudioLighting(scene);

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.06;
  controls.maxPolarAngle = Math.PI / 2 - 0.1;
  controls.minPolarAngle = 0.25;
  controls.minDistance = 6.5;
  controls.maxDistance = 30;
  controls.target.set(-0.8, 0, -0.8);

  let cameraGoalPos: THREE.Vector3 | null = null;
  let cameraGoalTarget: THREE.Vector3 | null = null;

  controls.addEventListener("start", () => {
    // Release camera autopilot as soon as the user orbits manually
    cameraGoalPos = null;
    cameraGoalTarget = null;
  });

  function setCameraGoal(position: [number, number, number], target: [number, number, number]): void {
    cameraGoalPos = new THREE.Vector3(position[0], position[1], position[2]);
    cameraGoalTarget = new THREE.Vector3(target[0], target[1], target[2]);
  }

  function updateCameraTransition(dt: number): void {
    if (cameraGoalPos && cameraGoalTarget) {
      const alpha = 1 - Math.exp(-3.4 * dt);
      camera.position.lerp(cameraGoalPos, alpha);
      controls.target.lerp(cameraGoalTarget, alpha);

      if (
        camera.position.distanceTo(cameraGoalPos) < 0.04 &&
        controls.target.distanceTo(cameraGoalTarget) < 0.04
      ) {
        cameraGoalPos = null;
        cameraGoalTarget = null;
      }
    }

    controls.update();
  }

  function projectToScreen(worldPos: THREE.Vector3): { x: number; y: number; visible: boolean } {
    const projected = worldPos.clone().project(camera);
    const visible = projected.z >= -1 && projected.z <= 1;
    const x = (projected.x * 0.5 + 0.5) * renderer.domElement.clientWidth;
    const y = (-projected.y * 0.5 + 0.5) * renderer.domElement.clientHeight;
    return { x, y, visible };
  }

  function attachPointer(
    pickables: THREE.Object3D[],
    onHover: (result: PickResult | null, clientX: number, clientY: number) => void,
    onClick: (result: PickResult | null, clientX: number, clientY: number) => void,
  ): void {
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();
    let downX = 0;
    let downY = 0;

    function pickAt(event: PointerEvent): PickResult | null {
      const rect = renderer.domElement.getBoundingClientRect();
      pointer.x = ((event.clientX - rect.left) / rect.width) * 2 - 1;
      pointer.y = -((event.clientY - rect.top) / rect.height) * 2 + 1;
      raycaster.setFromCamera(pointer, camera);
      const hits = raycaster.intersectObjects(pickables, false);

      for (const hit of hits) {
        if (!isObjectVisibleInHierarchy(hit.object)) {
          continue;
        }

        const data = hit.object.userData as Partial<PickResult>;
        if (data.kind === "machine" && data.machineId && data.appId) {
          return { kind: "machine", machineId: data.machineId, appId: data.appId };
        }

        if (data.kind === "app" && data.appId) {
          return { kind: "app", appId: data.appId };
        }

        if (data.kind === "special" && data.identity) {
          return { kind: "special", identity: data.identity };
        }
      }

      return null;
    }

    renderer.domElement.addEventListener("pointerdown", (event) => {
      downX = event.clientX;
      downY = event.clientY;
    });

    renderer.domElement.addEventListener("pointermove", (event) => {
      const pick = pickAt(event);
      if (pick) {
        renderer.domElement.style.cursor = "pointer";
      } else {
        renderer.domElement.style.cursor = "grab";
      }

      onHover(pick, event.clientX, event.clientY);
    });

    renderer.domElement.addEventListener("pointerup", (event) => {
      const moved = Math.hypot(event.clientX - downX, event.clientY - downY);
      if (moved > 6) {
        return;
      }

      onClick(pickAt(event), event.clientX, event.clientY);
    });

    renderer.domElement.addEventListener("pointerleave", () => {
      onHover(null, 0, 0);
    });
  }

  function resize(): void {
    const nextWidth = container.clientWidth || window.innerWidth;
    const nextHeight = container.clientHeight || window.innerHeight;
    camera.aspect = nextWidth / nextHeight;
    camera.updateProjectionMatrix();
    renderer.setSize(nextWidth, nextHeight);
  }

  return {
    scene,
    camera,
    renderer,
    controls,
    setCameraGoal,
    updateCameraTransition,
    projectToScreen,
    attachPointer,
    resize,
  };
}

// support
function isObjectVisibleInHierarchy(object: THREE.Object3D): boolean {
  let current: THREE.Object3D | null = object;
  while (current !== null) {
    if (!current.visible) {
      return false;
    }

    current = current.parent;
  }

  return true;
}
function setupStudioLighting(scene: THREE.Scene): void {
  const hemisphereLight = new THREE.HemisphereLight(0xfffdf8, 0xd4cfc4, 1.05);
  scene.add(hemisphereLight);

  const keyLight = new THREE.DirectionalLight(0xfff9ef, 1.65);
  keyLight.position.set(12, 22, 14);
  keyLight.castShadow = true;
  keyLight.shadow.mapSize.width = 2048;
  keyLight.shadow.mapSize.height = 2048;
  keyLight.shadow.camera.near = 2;
  keyLight.shadow.camera.far = 58;
  keyLight.shadow.camera.left = -18;
  keyLight.shadow.camera.right = 18;
  keyLight.shadow.camera.top = 18;
  keyLight.shadow.camera.bottom = -18;
  keyLight.shadow.bias = -0.0005;
  scene.add(keyLight);

  const rimLight = new THREE.DirectionalLight(0xdbeafe, 0.55);
  rimLight.position.set(-14, 10, -12);
  scene.add(rimLight);
}
