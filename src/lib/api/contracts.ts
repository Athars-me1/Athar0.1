export type Platform = "youtube" | "instagram" | "facebook" | "local" | "unknown";

export type AccessStatus =
  | "public"
  | "local"
  | "login_required"
  | "private"
  | "paid"
  | "drm"
  | "unsupported"
  | "unknown";

export type AudioFormat = "wav" | "mp3" | "m4a";
export type SeparationMode = "safe" | "balanced" | "hq_slow";

export type WorkflowType =
  | "download_video"
  | "extract_audio"
  | "download_and_extract"
  | "split_vocals"
  | "download_and_split"
  | "creator_pack"
  | "trim_export";

export type JobStatus =
  | "blocked"
  | "queued"
  | "running"
  | "completed"
  | "failed"
  | "cancelled"
  | "interrupted";

export type SourceInput = { kind: "url"; url: string } | { kind: "local_file"; path: string };

export type MediaSummary = {
  container: string | null;
  sizeBytes: number;
  width: number | null;
  height: number | null;
  videoCodec: string | null;
  audioCodec: string | null;
  hasVideo: boolean;
  hasAudio: boolean;
};

export type SourcePreview = {
  sourceId: string;
  kind: "url" | "local_file";
  platform: Platform;
  title: string;
  creator: string | null;
  durationMs: number | null;
  thumbnailPath: string | null;
  duplicateSourceId: string | null;
  accessStatus: AccessStatus;
  blockedReason: string | null;
  localPath: string | null;
  canonicalUrl: string | null;
  media: MediaSummary;
};

export type WorkflowOptions = {
  outputDirectory: string | null;
  audioFormat: AudioFormat | null;
  separationMode: SeparationMode | null;
  trimStartMs: number | null;
  trimEndMs: number | null;
  keepTemporaryWav: boolean | null;
};

export type WorkflowRequest = {
  sourceId: string;
  workflowType: WorkflowType;
  rightsConfirmed: boolean;
  options: WorkflowOptions;
};

export type WorkflowAccepted = { workflowId: string; initialJobIds: string[] };

export type JobRecord = {
  id: string;
  workflowId: string;
  jobType: string;
  status: JobStatus;
  progress: number;
  stageText: string | null;
  errorCode: string | null;
  errorMessage: string | null;
  sourceTitle: string | null;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
};

export type AssetRecord = {
  id: string;
  sourceId: string;
  workflowId: string | null;
  assetType: string;
  path: string;
  mimeType: string | null;
  codec: string | null;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  sizeBytes: number;
  sourceTitle: string | null;
  createdAt: string;
};

export type AppSettings = {
  outputDirectory: string;
  tempDirectory: string;
  cpuSafeMode: boolean;
  maxDownloads: number;
  maxMediaJobs: number;
  maxSeparationJobs: number;
  showRightsConfirmationEveryTime: boolean;
};

export type RightsPolicy = { version: string; summary: string; hardLimits: string[] };

export type ToolHealth = {
  name: string;
  status: "ok" | "missing";
  version: string | null;
  path: string | null;
};

export type SystemHealth = {
  appVersion: string;
  databaseOk: boolean;
  outputDirectory: string;
  tempDirectory: string;
  freeRamBytes: number | null;
  logicalCpus: number;
  tools: ToolHealth[];
};

export type RepairItemHealth = {
  id: string;
  displayName: string;
  status: "ok" | "unverified" | "missing" | "corrupt";
  path: string;
  installedSizeBytes: number | null;
  expectedSizeBytes: number | null;
  checksumVerified: boolean;
  version: string | null;
  message: string;
};

export type RepairHealth = {
  manifestVersion: string;
  releaseManifestPinned: boolean;
  databaseOk: boolean;
  outputDirectoryOk: boolean;
  tempDirectory: string;
  freeRamBytes: number;
  freeDiskBytes: number | null;
  tools: RepairItemHealth[];
  models: RepairItemHealth[];
  expiredTempBytes: number;
  partialDownloadBytes: number;
};

export type RepairInstallResult = {
  artifactId: string;
  destination: string;
  backupCreated: boolean;
  checksumVerified: boolean;
};

export type CleanupReport = {
  removedFiles: number;
  removedDirectories: number;
  freedBytes: number;
  failures: string[];
};

export type DiagnosticExport = { path: string; includedFiles: number; sizeBytes: number };

export type DashboardJob = {
  id: string;
  jobType: string;
  status: JobStatus;
  progress: number;
  stageText: string | null;
  sourceTitle: string | null;
  createdAt: string;
};

export type DashboardAsset = {
  id: string;
  assetType: string;
  path: string;
  sizeBytes: number;
  createdAt: string;
};

export type DashboardSummary = {
  totalSources: number;
  totalAssets: number;
  queuedJobs: number;
  runningJobs: number;
  failedJobs: number;
  completedJobs: number;
  totalAssetBytes: number;
  cpuSafeMode: boolean;
  recentJobs: DashboardJob[];
  recentAssets: DashboardAsset[];
};

export type OnboardingState = {
  completed: boolean;
  completedAt: string | null;
  policyVersion: string | null;
};

export type JobProgressEvent = {
  jobId: string;
  workflowId: string;
  status: JobStatus;
  stage: string;
  progress: number;
};

export type JobFinishedEvent = {
  jobId: string;
  workflowId: string;
  result: "completed" | "failed" | "cancelled";
  assetIds: string[];
  errorMessage: string | null;
};
