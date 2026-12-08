import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  AssetRecord,
  CleanupReport,
  DashboardSummary,
  DiagnosticExport,
  JobRecord,
  OnboardingState,
  RepairHealth,
  RepairInstallResult,
  RightsPolicy,
  SourceInput,
  SourcePreview,
  SystemHealth,
  WorkflowAccepted,
  WorkflowRequest
} from "./contracts";

export const getRightsPolicy = () => invoke<RightsPolicy>("get_rights_policy");
export const inspectSource = (input: SourceInput) =>
  invoke<SourcePreview>("inspect_source", { input });
export const createWorkflow = (request: WorkflowRequest) =>
  invoke<WorkflowAccepted>("create_workflow", { request });
export const listJobs = (limit = 200) => invoke<JobRecord[]>("list_jobs", { limit });
export const retryJob = (jobId: string) => invoke<string>("retry_job", { jobId });
export const cancelJob = (jobId: string) => invoke<void>("cancel_job", { jobId });
export const listAssets = (limit = 200) => invoke<AssetRecord[]>("list_assets", { limit });
export const openAsset = (assetId: string) => invoke<void>("open_asset", { assetId });
export const revealAsset = (assetId: string) => invoke<void>("reveal_asset", { assetId });
export const getSettings = () => invoke<AppSettings>("get_settings");
export const updateSettings = (settings: AppSettings) =>
  invoke<AppSettings>("update_settings", { settings });
export const runHealthCheck = () => invoke<SystemHealth>("run_health_check");
export const getRepairHealth = () => invoke<RepairHealth>("get_repair_health");
export const repairArtifactFromFile = (artifactId: string, sourcePath: string) =>
  invoke<RepairInstallResult>("repair_artifact_from_file", { artifactId, sourcePath });
export const clearExpiredTemp = () => invoke<CleanupReport>("clear_expired_temp");
export const exportDiagnosticZip = (destinationDirectory: string) =>
  invoke<DiagnosticExport>("export_diagnostic_zip", { destinationDirectory });
export const getDashboardSummary = () => invoke<DashboardSummary>("get_dashboard_summary");
export const getOnboardingState = () => invoke<OnboardingState>("get_onboarding_state");
export const completeOnboarding = () => invoke<OnboardingState>("complete_onboarding");

export function errorText(caught: unknown, fallback: string): string {
  if (typeof caught === "string") return caught;
  if (caught && typeof caught === "object" && "message" in caught) {
    return String((caught as { message: unknown }).message);
  }
  return fallback;
}
