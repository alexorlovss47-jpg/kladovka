/**
 * Список установленных программ для сайдбара.
 *
 * Загружается один раз при старте (сканирование + чтение plist — тяжёлое,
 * на старте не блокирует первое открытие каталога). Фильтр по имени —
 * локальный, чистая функция вынесена ради теста.
 */

import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { AppEntry } from "../types";

/** Отфильтровать программы по подстроке имени (без учёта регистра). */
export function filterApps(apps: AppEntry[], q: string): AppEntry[] {
  const needle = q.trim().toLowerCase();
  if (!needle) return apps;
  return apps.filter((a) => a.name.toLowerCase().includes(needle));
}

export function useApps(enabled: boolean) {
  // setApps наружу — для точечного обновления одной программы после
  // пересчёта её следа (0.2.5), без повторного полного скана.
  const [apps, setApps] = useState<AppEntry[] | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    invoke<AppEntry[]>("list_apps_command")
      .then((r) => alive && setApps(r))
      .catch(() => alive && setApps([]));
    return () => {
      alive = false;
    };
  }, [enabled]);

  const reload = useCallback(() => {
    invoke<AppEntry[]>("list_apps_command")
      .then((r) => setApps(r))
      .catch(() => {});
  }, []);

  return { apps, setApps, reload };
}
