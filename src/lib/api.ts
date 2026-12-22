// Typed wrappers around the Rust commands (src-tauri/src/lib.rs).
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { tr, trDeep } from "./i18n";

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** Answers that hold the user's data or are sent back to the Rust side: never translated. */
const DATA = new Set(["get_config", "import_config", "reset_config", "export_config", "get_snapshot", "get_recent", "get_static_info", "get_logs", "data_dir", "language", "games_list", "games_extra", "game_update", "game_add_manual", "storage_children", "diag_report", "diag_issue_text", "dev_reports", "stats_history", "power_report"]);

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  try {
    const r = await invoke<T>(cmd, args);
    return DATA.has(cmd) ? r : trDeep(r);
  } catch (e) {
    throw tr(String(e));
  }
}

/** Image source for a local file path or a URL. */
export function imgSrc(p: string): string {
  if (!p) return "";
  if (/^https?:\/\//i.test(p) || p.startsWith("data:")) return p;
  return isTauri ? convertFileSrc(p) : p;
}

// ---------------------------------------------------------------- types

export interface Sensor {
  hardware: string; hw_kind: string; group: string; name: string;
  value: number | null; min: number | null; max: number | null; unit: string; id: string;
}
export interface NamedValue { hardware: string; name: string; value: number | null; unit: string; id: string }
export interface Snapshot {
  ts: number;
  cpu: { name: string; cores: number; threads: number; load: number; per_core: number[]; freq_mhz: number[]; temp: number | null; power: number | null; voltage: number | null };
  gpu: { name: string; driver: string; load: number | null; temp: number | null; hotspot: number | null; mem_temp: number | null; core_clock: number | null; mem_clock: number | null; vram_used_mb: number | null; vram_total_mb: number | null; power: number | null; fan_rpm: number | null; fan_percent: number | null };
  ram: { total: number; used: number; available: number; percent: number; speed_mhz: number | null };
  disks: { name: string; mount: string; fs: string; kind: string; total: number; free: number }[];
  net: { name: string; rx_bps: number; tx_bps: number; ips: string[] }[];
  net_rx_bps: number; net_tx_bps: number; latency_ms: number | null; latency_host: string;
  fans: NamedValue[]; temps: NamedValue[];
  lhm_ok: boolean; lhm_error: string; gpu_counters_ok: boolean;
  sensors: Sensor[];
}
export interface MiniPoint { ts: number; cpu: number; gpu: number | null; cpu_temp: number | null; gpu_temp: number | null; ram: number; rx: number; tx: number; watts: number | null }
export interface StaticInfo { gpu_name: string; gpu_vendor: "amd" | "nvidia" | "intel" | "other" | ""; gpu_driver: string; gpu_driver_date: string; gpu_vram_mb: number | null; ram_speed: number | null; os: string; board: string; gateway: string }

export interface RgbProfile { name: string; kind: string; colors: string[]; effect: string; speed: number; brightness: number; devices: string[]; openrgb_profile: string }
export interface FanProfile { name: string; config_file: string }
export interface ManualGame { id: string; name: string; exe: string; args: string; cover: string; category: string }
export interface AmdProfile { name: string; power_plan: string; game_mode: boolean | null; high_perf_gpu: boolean; adrenalin_notes: string[] }
export interface Trigger { kind: string; game_id: string }
export interface Action { kind: string; value: string }
export interface Rule { id: string; name: string; enabled: boolean; trigger: Trigger; actions: Action[]; restore_on_stop: boolean }
export interface AppConfig {
  general: { simulation_mode: boolean; start_with_windows: boolean; minimize_to_tray: boolean; setup_done: boolean; language: string; auto_update: boolean };
  appearance: { theme: string; primary: string; secondary: string; background: string; transparency: number; scale: number; animations: boolean; density: string };
  hardware: { poll_ms: number; lhm_url: string; lhm_path: string; cpu_temp_alert: number; gpu_temp_alert: number; latency_host: string; lhm_background: boolean };
  stats: { enabled: boolean; sample_interval_s: number; retention_days: number };
  power: PowerCfg;
  rgb: { host: string; port: number; openrgb_path: string; profiles: RgbProfile[]; active_profile: string; software: RgbSoftwareCfg };
  cooling: { fancontrol_path: string; profiles: FanProfile[]; active_profile: string; safe_config: string };
  games: { manual: ManualGame[]; favorites: string[]; hidden: string[]; categories: Record<string, string>; amd: Record<string, AmdSet[]>; profile_mode: string; kinds: Record<string, string> };
  amd: { profiles: AmdProfile[]; active_profile: string };
  wallpaper: { exe_path: string };
  automation: { enabled: boolean; rules: Rule[] };
  remote_play: { exe_path: string; ps5_ip: string; active_profile: string };
  notifications: { temp_alerts: boolean; automation_toasts: boolean };
  discord: { enabled: boolean; app_id: string };
  steam: { hide_window: boolean; quit_after: boolean; quit_delay_s: number };
  dashboard_shortcuts: { label: string; target: string }[];
  overlay: OverlayCfg;
  input_overlay: InputOverlayCfg;
  overlay_themes: SavedTheme[];
}

export interface PowerCfg { base_w: number; psu_efficiency: number; option: string; price_base: number; price_peak: number; price_off_peak: number; off_peak: { from: string; to: string }[]; price_date: string }
export interface PowerReport {
  buckets: { ts: number; cpu: number; gpu: number; other: number; cost: number; ms: number }[];
  measured_kwh: number; other_kwh: number; cost: number; ms: number; missing_ms: number;
  avg_w: number | null; peak_w: number | null; idle_w: number | null; game_w: number | null;
  games: { game_id: string; name: string; ms: number; kwh: number; cost: number; avg_w: number | null; avg_fps: number | null; fps_per_w: number | null }[];
}
export interface MonthStats { play_ms: number; top_game: [string, number] | null; best_fps: [string, number] | null; kwh: number; cost: number; ms: number }
export interface MonthReport { year: number; month: number; partial: boolean; cur: MonthStats; prev: MonthStats }
export interface PowerSummary {
  psu: { cpu_peak: number | null; gpu_peak: number | null; need_w: number | null; advice_w: number | null; game_ms: number };
  heat: { state: "none" | "stable" | "warmer"; game: string; before: number; now: number };
  days: { day: string; cpu_busy: number | null; gpu_busy: number | null; cpu_idle: number | null; gpu_idle: number | null }[];
  since: number | null;
}

export interface OverlayCfg {
  enabled: boolean; only_in_game: boolean; position: string; offset_x: number; offset_y: number; color: string; label_color: string;
  background: boolean; opacity: number; font_size: number; layout: string; items: string[]; alert_colors: boolean;
  font: string; rgb_mode: string; border: boolean; theme: string;
  bg_color: string; border_color: string; border_width: number; radius: number; padding: number; line_spacing: number;
  show_labels: boolean; text_outline: boolean; warm_color: string; hot_color: string; labels: Record<string, string>;
}
export interface InputOverlayCfg {
  enabled: boolean; layout: string; iso: boolean; show_keyboard: boolean; show_mouse: boolean; position: string; offset_x: number; offset_y: number;
  scale: number; key_color: string; pressed_color: string; text_color: string; opacity: number;
  rgb_mode: string; outline: boolean; fade_ms: number; rounded: boolean; font: string; theme: string;
  key_gap: number; show_labels: boolean; text_scale: number; border_color: string; mouse_color: string;
}
export interface SavedTheme { id: string; name: string; kind: "stats" | "input"; author: string; created: number; data: Record<string, unknown> }

export interface RgbMode { index: number; name: string; flags: number; speed_min: number; speed_max: number; brightness_min: number; brightness_max: number; colors_min: number; colors_max: number; speed: number; brightness: number; color_mode: number; colors: { r: number; g: number; b: number }[] }
export interface RgbDevice { index: number; device_type: number; type_name: string; name: string; vendor: string; description: string; location: string; active_mode: number; modes: RgbMode[]; zones: { name: string; leds_count: number }[]; leds: string[]; colors: { r: number; g: number; b: number }[] }
export interface StoppedSoftware { id: string; services: string[]; relaunch: string[]; ts: number }
export interface RgbSoftwareCfg { selected: string[]; stop_before_apply: boolean; restart_on_exit: boolean; stopped: StoppedSoftware[] }
export interface RgbVendor { id: string; label: string; warning: string; installed: boolean; running: boolean; processes: string[]; services: string[]; needs_admin: boolean; stopped_by_app: boolean }
export interface RgbStatus { connected: boolean; error: string; protocol: number; devices: RgbDevice[]; openrgb_profiles: string[]; openrgb_running: boolean; conflicts: string[]; effect_running: string }

export interface FcCurve { name: string; kind: string; points: [number, number][]; sensor: string }
export interface FcControl { name: string; identifier: string; enabled: boolean; curve: string; manual: boolean; manual_value: number | null }
export interface FcConfig { file: string; name: string; curves: FcCurve[]; controls: FcControl[]; error: string }
export interface CoolingStatus { installed: boolean; running: boolean; exe: string; version: string; configs: FcConfig[]; config_dir: string }

export interface Game { id: string; name: string; platform: string; install_dir: string; launch: string; launch_args: string; cover: string; hero: string; category: string; favorite: boolean; direct_launch: boolean; icon: string; exe_hints: string[] }
export interface PlayTime { game_id: string; name: string; total_ms: number; sessions: number; last: number }
export interface GameExtra { running: string[]; playtime: PlayTime[]; launches: [number, string, string][] }

export interface AmdFeature { name: string; available: boolean; control: string; detail: string }
export interface AmdStatus { gpu: string; is_amd: boolean; rdna_gen: number; driver_version: string; driver_date: string; adrenalin_installed: boolean; adrenalin_version: string; presentmon_available: boolean; features: AmdFeature[]; hags: boolean | null; game_mode: boolean | null; windowed_opt: boolean | null }
export interface FrameStats { process: string; seconds: number; frames: number; avg_fps: number | null; p1_low_fps: number | null; avg_frametime_ms: number | null; present_mode: string; error: string }

export interface WpItem { title: string; kind: string; file: string; preview: string; folder: string }
export interface WpStatus { installed: boolean; running: boolean; exe: string; current: [string, string][]; profiles: string[]; wallpapers: WpItem[] }

export interface WinInfo {
  theme: { apps_light: boolean; system_light: boolean; accent: string; transparency: boolean; wallpaper: string };
  startup: { name: string; command: string; scope: string; enabled: boolean; editable: boolean }[];
  power_plans: { guid: string; name: string; active: boolean }[];
  displays: { device: string; adapter: string; width: number; height: number; hz: number; bits: number; primary: boolean }[];
  audio: { name: string; kind: string; status: string }[];
  game_mode: boolean | null; hags: boolean | null; windowed_opt: boolean | null;
  static_info: StaticInfo; uptime_s: number; computer: string; user: string;
}

export interface Console { ip: string; status_code: number; state: string; host_name: string; host_type: string; host_id: string; system_version: string; running_app: string }
export interface RpWindow { hwnd: number; title: string; width: number; height: number; maximized: boolean }
export interface PsStatus {
  remote_play: { installed: boolean; exe: string; running: boolean; pid: number | null; window: RpWindow | null; cpu: number | null; gpu: number | null; mem_mb: number | null; download_url: string };
  controllers: { name: string; model: string; connection: string; status: string }[];
  active_profile: string;
}
export interface RpProfile { name: string; description: string; high_priority: boolean; power_plan: string | null; game_mode: boolean | null; gpu_high_perf: boolean; maximize: boolean; experimental: boolean; manual: string[] }
export interface RpTest { id: number; ts: number; profile: string; seconds: number; avg_gpu: number | null; avg_cpu: number | null; avg_latency: number | null; max_latency: number | null; lost_pings: number; rp_gpu: number | null; rp_cpu: number | null; fps: number | null; low_fps: number | null; note: string }

export interface AutoEvent { ts: number; rule: string; event: string; results: string[]; simulated: boolean }
export interface StatPoint { ts: number; cpu_load: number | null; cpu_temp: number | null; cpu_power: number | null; gpu_load: number | null; gpu_temp: number | null; gpu_power: number | null; ram_pct: number | null; vram_mb: number | null; cpu_clock: number | null; gpu_clock: number | null }
export interface Session { id: number; kind: string; game_id: string; name: string; platform: string; start: number; end: number | null; avg_cpu: number | null; avg_gpu: number | null; max_cpu_temp: number | null; max_gpu_temp: number | null }
export interface LogEntry { ts: number; level: string; module: string; message: string }
export interface ModuleDiag { module: string; status: "ok" | "partial" | "missing" | "error"; detail: string }

// ---- AMD settings (ADLX) / game page / crash analysis
export interface AmdSet { id: string; field: string; value: number }
export interface GameProfileInfo {
  kind: string; kind_chosen: boolean; hz: number; hz_seen: boolean; fps: number | null;
  choices: { id: string; sets: AmdSet[]; why: string }[];
  last: { id: string; label: string; state: "applied" | "refused" | "unsupported" }[];
}
export interface AdlxSetting { id: string; supported: boolean; enabled: boolean; value: number | null; value2: number | null; min: number; max: number; step: number; error: string }
export interface AdlxStatus { available: boolean; error: string; version: string; gpu: string; settings: AdlxSetting[] }
export interface GameSession { id: number; start: number; end: number | null; avg_fps: number | null; low_fps: number | null; avg_gpu: number | null; max_gpu_temp: number | null; max_hotspot: number | null; max_vram: number | null; crashed: boolean; kwh: number | null; cost: number | null; avg_w: number | null; avg_gpu_temp: number | null; fps_n: number; amd: string | null }
export interface GameDetail { total_ms: number; sessions: number; last: number | null; avg_fps: number | null; low_fps: number | null; fps_samples: number; history: GameSession[] }
export interface CrashEvent { ts: number; kind: string; app: string; module: string; code: string; detail: string }
export interface CrashInfo { ts: number; summary: string; events: CrashEvent[] }
export interface Suggestion { title: string; why: string; action: "amd" | "shader_cache" | "open_adrenalin" | "open_nvidia" | "info"; amd: AmdSet[] }
export interface CrashAnalysis { crashes: CrashInfo[]; pc_gpu_resets: CrashInfo[]; diagnosis: string; suggestions: Suggestion[] }

// ---- storage analysis
export interface StorageEntry { path: string; name: string; size: number; is_dir: boolean; modified: number; protected: boolean }
export interface DupGroup { size: number; paths: string[]; risky: boolean }
export interface StorageProgress { running: boolean; phase: string; root: string; files: number; bytes: number; current: string }
export interface StorageSummary { root: string; ts: number; elapsed_ms: number; files: number; dirs: number; bytes: number; denied: number; top_files: StorageEntry[]; top_dirs: StorageEntry[]; duplicates: DupGroup[]; dup_waste: number; types: { kind: string; bytes: number; count: number }[] }
export interface CleanTarget { id: string; label: string; why: string; paths: string[]; size: number }

/** Open the storage analysis page for a drive (handled by App). */
export const openStorage = (mount: string) => window.dispatchEvent(new CustomEvent("mcc:storage", { detail: mount }));

export interface GameAgg {
  game_id: string; name: string; platform: string; total_ms: number; sessions: number; last: number;
  avg_fps: number | null; low_fps: number | null; avg_cpu: number | null; avg_gpu: number | null;
  max_gpu_temp: number | null; max_hotspot: number | null; max_cpu_temp: number | null; max_vram: number | null; crashes: number; hz: number | null;
}
export interface GamesOverview { games: GameAgg[]; per_day: [string, number][]; total_ms: number; sessions: number }

export interface DiagCheck { id: string; label: string; status: "ok" | "missing" | "error" | "na"; detail: string }
export interface DiagReport { schema: number; app_version: string; os: string; gpu_vendor: string; gpu_name: string; gpu_driver: string; vram_gb: number | null; cpu: string; checks: DiagCheck[]; errors: string[] }
export interface DevReport { number: number; url: string; created_at: string; state: string; report: DiagReport }
