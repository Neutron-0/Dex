import { useState, useCallback, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { PhysicalSize } from "@tauri-apps/api/dpi";
import PetSVG from "./components/PetSVG";

import "./styles/global.css";
import "./styles/pet.css";

const CHAT_LABEL = "chat";
const SETTINGS_LABEL = "settings";

/** Get the current pet window position via Tauri IPC, with fallback. */
async function getPetPosition(): Promise<{ x: number; y: number }> {
  try {
    const pos = await invoke<{ x: number; y: number }>("get_pet_position");
    return pos;
  } catch {
    // Fallback: center of screen
    return {
      x: Math.round((window.screen.width - 260) / 2),
      y: Math.round((window.screen.height - 260) / 2),
    };
  }
}

/** Open or focus a secondary window positioned next to the pet. */
async function positionNextToPet(
  label: string,
  width: number,
  height: number
) {
  // Try to focus existing window first
  const existing = await WebviewWindow.getByLabel(label);
  if (existing) {
    await existing.setFocus();
    return;
  }

  const petPos = await getPetPosition();
  const petSize = 260; // matches tauri.conf.json
  const x = petPos.x + petSize + 8;
  const y = petPos.y + Math.round((petSize - height) / 2);

  new WebviewWindow(label, {
    url: label === CHAT_LABEL ? "/chat.html" : "/settings.html",
    title: label === CHAT_LABEL ? "Chat" : "Settings",
    width,
    height,
    x,
    y,
    transparent: true,
    decorations: false,
    alwaysOnTop: true,
    resizable: false,
    skipTaskbar: true,
    shadow: false,
  });
}

export default function App() {
  const [petMood, setPetMood] = useState<"idle" | "happy" | "thinking" | "sleepy">("idle");
  console.log("[Dex] Pet window loaded, React mounted");

  // Force WebView2 to re-composite by nudging window size on mount.
  // This works around the transparent-window redirection-bitmap bug.
  useEffect(() => {
    (async () => {
      try {
        const { getCurrentWindow } = await import("@tauri-apps/api/window");
        const win = getCurrentWindow();
        const size = await win.innerSize();
        await win.setSize(new PhysicalSize(size.width, size.height + 1));
        await new Promise((r) => setTimeout(r, 80));
        await win.setSize(new PhysicalSize(size.width, size.height));
      } catch (err) {
        console.warn("[Dex] Size nudge failed:", err);
      }
    })();
  }, []);

  // Listen for events from Rust (global shortcuts, tray menu)
  useEffect(() => {
    let cleanups: (() => void)[] = [];

    (async () => {
      const { listen } = await import("@tauri-apps/api/event");

      const unlisten1 = await listen("shortcut-chat", () => openChat());
      const unlisten2 = await listen("shortcut-settings", () => openSettings());
      const unlisten3 = await listen("force-settings", () => openSettings());
      const unlisten4 = await listen("toggle-pet-visibility", async () => {
        try {
          const { getCurrentWindow } = await import("@tauri-apps/api/window");
          const win = getCurrentWindow();
          if (await win.isVisible()) {
            await win.hide();
          } else {
            await win.show();
            await win.setFocus();
          }
        } catch (err) {
          console.warn("[Dex] Toggle visibility failed:", err);
        }
      });
      const unlisten5 = await listen("toggle-sleep", () => {
        setPetMood((prev) => (prev === "sleepy" ? "idle" : "sleepy"));
      });

      cleanups = [unlisten1, unlisten2, unlisten3, unlisten4, unlisten5];
    })();

    return () => {
      cleanups.forEach((fn) => fn());
    };
  }, []);

  const openChat = useCallback(async () => {
    await positionNextToPet(CHAT_LABEL, 380, 480);
  }, []);

  const openSettings = useCallback(async () => {
    await positionNextToPet(SETTINGS_LABEL, 340, 420);
  }, []);

  const handlePetClick = useCallback(() => {
    openChat();
    setPetMood("happy");
    setTimeout(() => setPetMood("idle"), 3000);
  }, [openChat]);

  const handlePetContext = useCallback(
    (e: React.MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      openSettings();
    },
    [openSettings]
  );

  return (
    <div
      className="app-container"
      onContextMenu={(e: React.MouseEvent) => {
        e.preventDefault();
        openSettings();
      }}
    >
      <div
        className="pet-wrapper"
        style={{ width: 180, height: 180 }}
      >
        <PetSVG
          mood={petMood}
          size={180}
          onClick={handlePetClick}
          onContextMenu={handlePetContext}
        />
      </div>
    </div>
  );
}
