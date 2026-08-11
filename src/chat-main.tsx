import { useState, useCallback, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import ChatBubble, { type ChatMessage } from "./components/ChatBubble";

import "./styles/global.css";
import "./styles/chat.css";

export default function ChatApp() {
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [isLoading, setIsLoading] = useState(false);
  // Index of the assistant bubble currently being streamed into.
  const streamingIndex = useRef<number | null>(null);

  // Consume the SSE events emitted by the Rust backend (brain.rs chat_stream):
  // chat-token appends text, chat-done/chat-error finalize the bubble.
  useEffect(() => {
    let cleanups: (() => void)[] = [];

    (async () => {
      const unlistenToken = await listen<{ text: string }>("chat-token", (event) => {
        setMessages((prev) => {
          const idx = streamingIndex.current;
          if (idx === null || idx >= prev.length) return prev;
          const next = [...prev];
          const msg = next[idx];
          next[idx] = { ...msg, content: msg.content + event.payload.text };
          return next;
        });
      });

      const unlistenDone = await listen<{ text: string }>("chat-done", (event) => {
        setMessages((prev) => {
          const idx = streamingIndex.current;
          if (idx === null || idx >= prev.length) return prev;
          const next = [...prev];
          next[idx] = { ...next[idx], content: event.payload.text };
          return next;
        });
        streamingIndex.current = null;
        setIsLoading(false);
      });

      const unlistenError = await listen<{ message: string }>("chat-error", (event) => {
        setMessages((prev) => {
          const idx = streamingIndex.current;
          if (idx !== null && idx < prev.length) {
            const next = [...prev];
            next[idx] = { ...next[idx], content: `⚠️ ${event.payload.message}` };
            return next;
          }
          return [...prev, { role: "assistant", content: `⚠️ ${event.payload.message}` }];
        });
        streamingIndex.current = null;
        setIsLoading(false);
      });

      cleanups = [unlistenToken, unlistenDone, unlistenError];
    })();

    return () => {
      cleanups.forEach((fn) => fn());
    };
  }, []);

  const handleSend = useCallback(
    async (text: string) => {
      const trimmed = text.trim();
      if (!trimmed || isLoading) return;

      const placeholderIndex = messages.length + 1; // after the user bubble
      setMessages((prev) => [
        ...prev,
        { role: "user", content: trimmed },
        { role: "assistant", content: "" },
      ]);
      streamingIndex.current = placeholderIndex;
      setIsLoading(true);

      try {
        const response = await invoke<{ content: string; engine: string }>("send_chat", {
          message: trimmed,
        });
        // chat-done already finalized the bubble; this is the safety net.
        setMessages((prev) => {
          const idx = streamingIndex.current;
          if (idx !== null && idx < prev.length) {
            const next = [...prev];
            next[idx] = { ...next[idx], content: response.content };
            return next;
          }
          return prev;
        });
      } catch (err) {
        setMessages((prev) => {
          const idx = streamingIndex.current;
          const text = `⚠️ ${String(err)}`;
          if (idx !== null && idx < prev.length) {
            const next = [...prev];
            next[idx] = { ...next[idx], content: text };
            return next;
          }
          return [...prev, { role: "assistant", content: text }];
        });
      } finally {
        streamingIndex.current = null;
        setIsLoading(false);
      }
    },
    [isLoading, messages.length]
  );

  const handleClose = useCallback(async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      await win.close();
    } catch {
      window.close();
    }
  }, []);

  return (
    <div style={{ width: "100vw", height: "100vh" }}>
      <ChatBubble
        messages={messages}
        onSend={handleSend}
        isLoading={isLoading}
        onClose={handleClose}
      />
    </div>
  );
}
