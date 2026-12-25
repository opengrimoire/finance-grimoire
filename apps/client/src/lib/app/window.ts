import { getContext, setContext } from "svelte";
import type { AppWindow } from "$lib/backend";

const KEY = Symbol("window");

/** Gives the window to every part below the caller, because a dialog also needs its buttons. */
export const provideWindow = (appWindow: AppWindow): AppWindow => setContext(KEY, appWindow);

/** Returns the window, or nothing on a page that shows parts without the app. */
export const currentWindow = (): AppWindow | undefined => getContext<AppWindow | undefined>(KEY);
