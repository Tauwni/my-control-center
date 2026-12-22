// Runs before the first image: the startup animation uses the colours and the "animations" setting of the last run.
try {
  var b = JSON.parse(localStorage.getItem("mcc:boot") || "{}"), r = document.documentElement;
  if (b.primary) r.style.setProperty("--primary", b.primary);
  if (b.secondary) r.style.setProperty("--secondary", b.secondary);
  if (b.bg) r.style.setProperty("--bg", b.bg);
  if (b.animations === false) r.classList.add("boot-still");
} catch (e) { /* first run: default look */ }
