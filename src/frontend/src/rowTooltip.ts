import type { SyntheticEvent } from "react";

export function positionRowTooltip(event: SyntheticEvent<HTMLElement>) {
  const trigger = event.currentTarget;
  const tooltip = trigger.querySelector<HTMLElement>(".row-tooltip");
  const panel = trigger.closest(".dashboard-main");
  if (!tooltip || !panel) return;

  const anchor = trigger.getBoundingClientRect();
  const bounds = panel.getBoundingClientRect();
  const spaceAbove = anchor.top - Math.max(0, bounds.top);
  tooltip.classList.toggle("below", spaceAbove < tooltip.offsetHeight);

  const centered = anchor.left + (anchor.width - tooltip.offsetWidth) / 2;
  const rightLimit = bounds.left + panel.clientWidth - tooltip.offsetWidth;
  const left = Math.max(bounds.left, Math.min(centered, rightLimit));
  tooltip.style.left = `${left - anchor.left}px`;
}
