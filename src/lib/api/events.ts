import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { JobFinishedEvent, JobProgressEvent } from "./contracts";

export function onJobProgress(callback: (event: JobProgressEvent) => void): Promise<UnlistenFn> {
  return listen<JobProgressEvent>("job://progress", (event) => callback(event.payload));
}

export function onJobFinished(callback: (event: JobFinishedEvent) => void): Promise<UnlistenFn> {
  return listen<JobFinishedEvent>("job://finished", (event) => callback(event.payload));
}
