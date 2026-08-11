import { useState, useRef, useEffect } from "react";

export interface ChatMessage {
  role: "user" | "assistant";
  content: string;
  engine?: "gemini" | "openai";
}

interface ChatBubbleProps {
  messages: ChatMessage[];
  onSend: (text: string) => void;
  isLoading: boolean;
  onClose: () => void;
}

/**
 * Glassmorphism chat bubble anchored to pet.
 * Features: streaming text display, keyboard input, scroll history.
 */
export default function ChatBubble({ messages, onSend, isLoading, onClose }: ChatBubbleProps) {
  const [input, setInput] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  // Auto-scroll to bottom on new messages
  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [messages, isLoading]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      const trimmed = input.trim();
      if (trimmed && !isLoading) {
        onSend(trimmed);
        setInput("");
      }
    }
  };

  const handleSendClick = () => {
    const trimmed = input.trim();
    if (trimmed && !isLoading) {
      onSend(trimmed);
      setInput("");
    }
  };

  return (
    <div className="chat-overlay" onClick={onClose}>
      <div className="chat-panel" onClick={(e) => e.stopPropagation()}>
        {/* Header */}
        <div className="chat-header">
          <div className="chat-header-left">
            <span className="chat-title">💬 Chat</span>
          </div>
          <button className="chat-close" onClick={onClose}>✕</button>
        </div>

        {/* Messages */}
        <div className="chat-messages" ref={scrollRef}>
          {messages.length === 0 && (
            <div className="chat-empty">
              <span className="chat-empty-icon">💬</span>
              <span className="chat-empty-text">Say something to Dex!</span>
            </div>
          )}
          {messages.map((msg, i) => (
            <div key={i} className={`chat-msg-row ${msg.role}`}>
              {msg.role === "assistant" && <span className="chat-avatar">🐾</span>}
              <div className={`chat-msg ${msg.role}`}>
                <span className="chat-msg-text">{msg.content}</span>
                {msg.engine && (
                  <span className="chat-msg-engine">
                    {msg.engine === "gemini" ? "✨ Gemini" : "🧠 OpenAI"}
                  </span>
                )}
              </div>
            </div>
          ))}
          {isLoading && (
            <div className="chat-msg-row assistant">
              <span className="chat-avatar">🐾</span>
              <div className="chat-msg assistant">
                <span className="chat-msg-text chat-typing">
                  <span className="chat-typing-dot">.</span>
                  <span className="chat-typing-dot">.</span>
                  <span className="chat-typing-dot">.</span>
                </span>
              </div>
            </div>
          )}
        </div>

        {/* Input */}
        <div className="chat-input-row">
          <input
            className="chat-input"
            type="text"
            placeholder="Type a message..."
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={handleKeyDown}
            disabled={isLoading}
          />
          <button
            className="chat-send"
            onClick={handleSendClick}
            disabled={isLoading || !input.trim()}
          >
            ➤
          </button>
        </div>
      </div>
    </div>
  );
}
