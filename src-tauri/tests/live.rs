//! Live checks against the real machine. Read-only: nothing here changes the system.
//! Run with: cargo test --test live -- --ignored --nocapture --test-threads=1

use mcc_lib::*;

#[test]
#[ignore]
fn live_sensors() {
    let si = sensors::load_static_info();
    println!("static: gpu={} driver={} date={} vram={:?} ram={:?} os={} gw={}", si.gpu_name, si.gpu_driver, si.gpu_driver_date, si.gpu_vram_mb, si.ram_speed, si.os, si.gateway);
    let mut c = sensors::Collector::new(si);
    let _ = c.collect("http://127.0.0.1:8085/data.json", "");
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let s = c.collect("http://127.0.0.1:8085/data.json", "");
    println!("cpu: {} cores={} threads={} load={:.1} freq0={:?}", s.cpu.name, s.cpu.cores, s.cpu.threads, s.cpu.load, s.cpu.freq_mhz.first());
    println!("gpu: {} load={:?} vram={:?}/{:?} counters={}", s.gpu.name, s.gpu.load, s.gpu.vram_used_mb, s.gpu.vram_total_mb, s.gpu_counters_ok);
    println!("ram: {:.1}% of {} GB", s.ram.percent, s.ram.total / 1_073_741_824);
    for d in &s.disks {
        println!("disk {} {} {} free={}/{}", d.mount, d.name, d.kind, d.free / 1_073_741_824, d.total / 1_073_741_824);
    }
    for n in s.net.iter().take(3) {
        println!("net {} rx={:.0} tx={:.0} ips={:?}", n.name, n.rx_bps, n.tx_bps, n.ips);
    }
    println!("latency {:?} ms to {}", s.latency_ms, s.latency_host);
    println!("lhm ok={} err={} sensors={}", s.lhm_ok, s.lhm_error, s.sensors.len());
    assert!(s.cpu.threads > 0);
    assert!(s.ram.total > 0);
    assert!(s.gpu_counters_ok, "GPU performance counters should exist on Windows 10+");
}

#[test]
#[ignore]
fn live_openrgb_read_only() {
    match openrgb::Client::connect("127.0.0.1", 6742) {
        Ok(mut c) => {
            println!("OpenRGB protocol {}", c.protocol);
            let devs = c.devices().expect("devices");
            for d in &devs {
                println!(
                    "#{} [{}] {} ({}) modes={:?} zones={} leds={} active={}",
                    d.index,
                    d.type_name,
                    d.name,
                    d.vendor,
                    d.modes.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
                    d.zones.len(),
                    d.colors.len(),
                    d.active_mode
                );
            }
            println!("profiles: {:?}", c.profiles());
        }
        Err(e) => println!("OpenRGB not reachable: {e}"),
    }
}

#[test]
#[ignore]
fn live_games() {
    let g = games::scan(&config::GamesCfg::default());
    for x in &g {
        println!("{:<12} {:<40} {} | cover={}", x.platform, x.name, x.install_dir, if x.cover.is_empty() { "-" } else { &x.cover[..x.cover.len().min(60)] });
    }
    assert!(!g.is_empty());
}

#[test]
#[ignore]
fn live_misc() {
    let wp = wallpaper::status(&config::WallpaperCfg::default().exe_path);
    println!("WE installed={} running={} current={:?} profiles={:?} wallpapers={}", wp.installed, wp.running, wp.current, wp.profiles, wp.wallpapers.len());
    for w in wp.wallpapers.iter().take(3) {
        println!("  {} [{}] {} preview={}", w.title, w.kind, w.file, w.preview);
    }
    let fc = cooling::status(&config::CoolingCfg::default().fancontrol_path);
    println!("FanControl installed={} running={} version={} configs={}", fc.installed, fc.running, fc.version, fc.configs.len());
    for c in &fc.configs {
        println!("  {} curves={} controls={} err={}", c.name, c.curves.len(), c.controls.len(), c.error);
    }
    println!("power plans: {:?}", winmgr::power_plans().iter().map(|p| format!("{} {} {}", p.name, p.guid, p.active)).collect::<Vec<_>>());
    for d in winmgr::displays() {
        println!("display {} {}x{}@{} {} primary={}", d.device, d.width, d.height, d.hz, d.adapter, d.primary);
    }
    println!("audio: {:?}", winmgr::audio_devices().iter().map(|a| format!("{} ({})", a.name, a.kind)).collect::<Vec<_>>());
    println!("startup: {}", winmgr::startup_apps().len());
    let t = winmgr::theme();
    println!("theme apps_light={} sys_light={} accent={}", t.apps_light, t.system_light, t.accent);
    println!("game mode={:?} hags={:?} windowed_opt={:?}", winmgr::game_mode(), winmgr::hags_enabled(), winmgr::windowed_optimizations());
    let si = sensors::load_static_info();
    let a = amd::status(&si);
    println!("AMD is_amd={} rdna={} adrenalin={} {} presentmon={}", a.is_amd, a.rdna_gen, a.adrenalin_installed, a.adrenalin_version, a.presentmon_available);
    println!("controllers: {:?}", playstation::controllers().iter().map(|c| format!("{} {}", c.model, c.connection)).collect::<Vec<_>>());
    println!("remote play client: {:?}", playstation::find_client(""));
    println!("PS discovery: {:?}", playstation::discover("", 1500));
    println!("rgb status conflicts: {:?}", rgb::RgbEngine::new("127.0.0.1", 6742).status().conflicts);
}
