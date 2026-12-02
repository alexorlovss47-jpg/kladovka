/**
 * Проверка новых релизов на GitHub.
 *
 * Приложение не обновляет себя само: оно спрашивает последний релиз и, если он
 * новее текущей сборки, показывает плашку со ссылкой на страницу загрузки.
 * Скачивание и установка остаются за пользователем — так не нужны ключи
 * подписи обновлений, и ничего не ломается, если релиз окажется битым.
 */

import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";

/** Ответ Rust-команды `latest_release`. */
export type ReleaseInfo = {
  latest: string;
  url: string;
  title: string;
  /** Версия запущенной сборки, приходит из Rust (`CARGO_PKG_VERSION`). */
  current: string;
};

/** Сравнивает "1.2.3" по числовым компонентам, а не по строке. */
export function isNewer(candidate: string, current: string): boolean {
  const parse = (v: string): number[] => {
    const parts = v
      .trim()
      .replace(/^v/i, "")
      .split(/[.\-+]/)
      .slice(0, 3)
      .map((p) => Number.parseInt(p, 10) || 0);
    while (parts.length < 3) parts.push(0);
    return parts;
  };
  const a = parse(candidate);
  const b = parse(current);
  for (let i = 0; i < 3; i++) {
    if (a[i] > b[i]) return true;
    if (a[i] < b[i]) return false;
  }
  return false;
}

/** Запрос последнего релиза. Ошибки сети не считаются фатальными. */
export async function fetchLatest(): Promise<ReleaseInfo | null> {
  try {
    return await invoke<ReleaseInfo>("latest_release");
  } catch {
    // Нет сети или GitHub недоступен: тихо живём дальше, это не ошибка UI.
    return null;
  }
}

type State = {
  /** Есть релиз новее текущей версии. */
  available: ReleaseInfo | null;
  /** Идёт проверка. */
  checking: boolean;
  /** Пользователь закрыл плашку в этой сессии. */
  dismissed: boolean;
  /** Последняя проверка ничего не нашла (для кнопки «Проверить»). */
  upToDate: boolean;
  /** Версия запущенной сборки, как её сообщил Rust. */
  current: string | null;
};

/**
 * Проверяет релизы один раз при запуске и по требованию (кнопка в настройках).
 * `enabled` выключают тесты, чтобы не ходить в сеть.
 */
export function useUpdateCheck(enabled = true) {
  const [state, setState] = useState<State>({
    available: null,
    checking: false,
    dismissed: false,
    upToDate: false,
    current: null,
  });

  const check = useCallback(async () => {
    setState((s) => ({ ...s, checking: true, upToDate: false }));
    const info = await fetchLatest();
    setState((s) => ({
      ...s,
      checking: false,
      available: info && isNewer(info.latest, info.current) ? info : null,
      // При ручной проверке плашка должна показаться снова: пользователь сам попросил.
      dismissed: false,
      upToDate: !!info && !(isNewer(info.latest, info.current)),
      current: info?.current ?? s.current,
    }));
  }, []);

  useEffect(() => {
    if (!enabled) return;
    void check();
  }, [enabled, check]);

  const dismiss = useCallback(() => setState((s) => ({ ...s, dismissed: true })), []);

  return {
    ...state,
    check,
    dismiss,
    /** Плашку видно, только если есть что показать и её не закрыли. */
    show: !!state.available && !state.dismissed,
  };
}
