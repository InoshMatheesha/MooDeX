// router.ts - Swap the main view; each view disposes its listeners and grid on exit.
export type Route = "dashboard" | "library" | "pc" | "discover" | "settings";

// `ready` settles when the first data is in; `attached` runs once the view is in the page.
export interface View {
  el: HTMLElement;
  dispose: () => void;
  ready?: Promise<void>;
  attached?: () => void;
}

type Mount = (route: Route) => void;
let mountFn: Mount = () => {};

export function setMount(fn: Mount): void {
  mountFn = fn;
}

export function navigate(route: Route): void {
  mountFn(route);
}
