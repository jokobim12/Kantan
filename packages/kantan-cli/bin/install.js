#!/usr/bin/env node
const { spawnSync } = require("child_process");

if (process.platform !== "win32") {
  console.error("Saat ini installer Kantan v1.0.0 baru tersedia untuk Windows.");
  process.exit(1);
}

const cmd = 'irm https://raw.githubusercontent.com/jokobim12/Kantan/main/install.ps1 | iex';
const res = spawnSync(
  "powershell",
  ["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd],
  { stdio: "inherit" }
);

process.exit(res.status ?? 0);
