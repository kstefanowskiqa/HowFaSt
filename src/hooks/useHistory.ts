import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { HistoryEntry, HistoryFilter } from "../types/telemetry";

export function useHistory() {
  const [filter, setFilter] = useState<HistoryFilter>("all");
  const [entries, setEntries] = useState<HistoryEntry[]>([]);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const loadHistory = useCallback(async (activeFilter: HistoryFilter) => {
    setLoading(true);
    setError(null);
    try {
      const rows = await invoke<HistoryEntry[]>("get_history", {
        engineFilter: activeFilter === "all" ? null : activeFilter,
        limit: 200,
      });
      setEntries(rows);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadHistory(filter);
  }, [filter, loadHistory]);

  useEffect(() => {
    const unlisten = listen("howfast://history-updated", () => {
      loadHistory(filter);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [filter, loadHistory]);

  const deleteEntry = useCallback(
    async (id: number) => {
      try {
        await invoke<boolean>("delete_history_entry", { id });
        setEntries((prev) => prev.filter((e) => e.id !== id));
      } catch (err) {
        setError(String(err));
      }
    },
    []
  );

  const clearAll = useCallback(async () => {
    try {
      await invoke<number>("clear_history");
      setEntries([]);
    } catch (err) {
      setError(String(err));
    }
  }, []);

  const fetchCsv = useCallback(async (): Promise<string> => {
    return invoke<string>("export_history_csv", {
      engineFilter: filter === "all" ? null : filter,
    });
  }, [filter]);

  return {
    filter,
    setFilter,
    entries,
    loading,
    error,
    reload: () => loadHistory(filter),
    deleteEntry,
    clearAll,
    fetchCsv,
  };
}
