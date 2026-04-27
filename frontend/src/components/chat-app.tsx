"use client";

import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  Bot,
  Loader2,
  Menu,
  MessageSquare,
  PanelLeftClose,
  Plus,
  Send,
  User
} from "lucide-react";
import { FormEvent, useMemo, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  Conversation,
  Message,
  listConversations,
  listMessages,
  streamChat
} from "@/lib/api";

type DraftMessage = {
  id: string;
  role: "user" | "assistant";
  content: string;
  pending?: boolean;
};

type VisibleMessage = Message | DraftMessage;

function titleFor(conversation: Conversation) {
  return conversation.title.trim() || "Untitled conversation";
}

function Sidebar({
  conversations,
  selectedId,
  isLoading,
  onSelect,
  onNewChat,
  onClose
}: {
  conversations: Conversation[];
  selectedId?: string;
  isLoading: boolean;
  onSelect: (id: string) => void;
  onNewChat: () => void;
  onClose: () => void;
}) {
  return (
    <aside className="flex h-full w-full flex-col bg-ink text-white md:w-72">
      <div className="flex h-16 items-center justify-between border-b border-white/10 px-4">
        <div>
          <p className="text-sm font-semibold">GPT Copy</p>
          <p className="text-xs text-white/55">Local OpenRouter shell</p>
        </div>
        <button
          type="button"
          aria-label="Close sidebar"
          className="rounded-md p-2 text-white/70 hover:bg-white/10 md:hidden"
          onClick={onClose}
        >
          <PanelLeftClose className="h-5 w-5" />
        </button>
      </div>

      <div className="p-3">
        <button
          type="button"
          className="flex h-10 w-full items-center justify-center gap-2 rounded-md border border-white/15 text-sm font-medium text-white hover:bg-white/10"
          onClick={onNewChat}
        >
          <Plus className="h-4 w-4" />
          New chat
        </button>
      </div>

      <nav className="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        {isLoading ? (
          <div className="flex items-center gap-2 px-3 py-2 text-sm text-white/55">
            <Loader2 className="h-4 w-4 animate-spin" />
            Loading chats
          </div>
        ) : null}

        {!isLoading && conversations.length === 0 ? (
          <p className="px-3 py-2 text-sm text-white/55">No saved conversations yet.</p>
        ) : null}

        {conversations.map((conversation) => {
          const selected = selectedId === conversation.id;
          return (
            <button
              key={conversation.id}
              type="button"
              className={`mb-1 flex h-11 w-full items-center gap-2 rounded-md px-3 text-left text-sm ${
                selected ? "bg-white/15 text-white" : "text-white/75 hover:bg-white/10"
              }`}
              onClick={() => onSelect(conversation.id)}
            >
              <MessageSquare className="h-4 w-4 shrink-0" />
              <span className="truncate">{titleFor(conversation)}</span>
            </button>
          );
        })}
      </nav>
    </aside>
  );
}

function Transcript({
  messages,
  isLoading,
  error
}: {
  messages: VisibleMessage[];
  isLoading: boolean;
  error?: string;
}) {
  if (isLoading) {
    return (
      <div className="flex flex-1 items-center justify-center text-sm text-neutral-500">
        <Loader2 className="mr-2 h-4 w-4 animate-spin" />
        Loading transcript
      </div>
    );
  }

  if (messages.length === 0) {
    return (
      <div className="mx-auto flex w-full max-w-2xl flex-1 flex-col items-center justify-center px-6 text-center">
        <div className="mb-4 rounded-full border border-line bg-white p-3 text-accent">
          <Bot className="h-7 w-7" />
        </div>
        <h1 className="text-2xl font-semibold text-ink">Start a conversation</h1>
        <p className="mt-2 max-w-md text-sm leading-6 text-neutral-600">
          Ask a question and GPT Copy will stream the assistant response as it arrives.
        </p>
        {error ? <ErrorBanner message={error} /> : null}
      </div>
    );
  }

  return (
    <div className="mx-auto w-full max-w-3xl flex-1 space-y-5 px-4 py-6 sm:px-6">
      {error ? <ErrorBanner message={error} /> : null}
      {messages.map((message) => (
        <article key={message.id} className="flex gap-3">
          <div
            className={`mt-1 flex h-8 w-8 shrink-0 items-center justify-center rounded-md ${
              message.role === "user" ? "bg-neutral-900 text-white" : "bg-accent text-white"
            }`}
          >
            {message.role === "user" ? <User className="h-4 w-4" /> : <Bot className="h-4 w-4" />}
          </div>
          <div className="min-w-0 flex-1">
            <div className="mb-1 text-xs font-semibold uppercase tracking-normal text-neutral-500">
              {message.role === "user" ? "You" : "Assistant"}
            </div>
            <div className="prose prose-neutral max-w-none text-[15px] leading-7">
              {message.content ? (
                <ReactMarkdown remarkPlugins={[remarkGfm]}>{message.content}</ReactMarkdown>
              ) : (
                <span className="inline-flex items-center gap-2 text-neutral-500">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  Thinking
                </span>
              )}
            </div>
          </div>
        </article>
      ))}
    </div>
  );
}

function ErrorBanner({ message }: { message: string }) {
  return (
    <div className="mt-4 flex w-full items-start gap-2 rounded-md border border-red-200 bg-red-50 px-3 py-2 text-left text-sm text-red-700">
      <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
      <span>{message}</span>
    </div>
  );
}

function Composer({
  value,
  disabled,
  onChange,
  onSubmit
}: {
  value: string;
  disabled: boolean;
  onChange: (value: string) => void;
  onSubmit: () => void;
}) {
  const canSubmit = value.trim().length > 0 && !disabled;

  function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (canSubmit) {
      onSubmit();
    }
  }

  return (
    <form onSubmit={handleSubmit} className="mx-auto w-full max-w-3xl px-3 pb-3 sm:px-6 sm:pb-5">
      <div className="flex min-h-14 items-end gap-2 rounded-lg border border-line bg-white p-2 shadow-sm">
        <textarea
          className="max-h-40 min-h-10 flex-1 resize-none border-0 bg-transparent px-2 py-2 text-[15px] leading-6 text-ink outline-none placeholder:text-neutral-400"
          placeholder="Message GPT Copy"
          value={value}
          rows={1}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.shiftKey) {
              event.preventDefault();
              if (canSubmit) {
                onSubmit();
              }
            }
          }}
        />
        <button
          type="submit"
          aria-label="Send message"
          disabled={!canSubmit}
          className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md bg-ink text-white hover:bg-neutral-700 disabled:cursor-not-allowed disabled:bg-neutral-300"
        >
          {disabled ? <Loader2 className="h-4 w-4 animate-spin" /> : <Send className="h-4 w-4" />}
        </button>
      </div>
    </form>
  );
}

export function ChatApp() {
  const queryClient = useQueryClient();
  const [selectedConversationId, setSelectedConversationId] = useState<string | undefined>();
  const [draftMessages, setDraftMessages] = useState<DraftMessage[]>([]);
  const [input, setInput] = useState("");
  const [isStreaming, setIsStreaming] = useState(false);
  const [streamError, setStreamError] = useState<string | undefined>();
  const [sidebarOpen, setSidebarOpen] = useState(false);

  const conversationsQuery = useQuery({
    queryKey: ["conversations"],
    queryFn: listConversations
  });

  const messagesQuery = useQuery({
    queryKey: ["messages", selectedConversationId],
    queryFn: () => listMessages(selectedConversationId as string),
    enabled: Boolean(selectedConversationId)
  });

  const messages = useMemo<VisibleMessage[]>(() => {
    return [...(messagesQuery.data ?? []), ...draftMessages];
  }, [draftMessages, messagesQuery.data]);

  function resetForNewChat() {
    setSelectedConversationId(undefined);
    setDraftMessages([]);
    setStreamError(undefined);
    setSidebarOpen(false);
  }

  async function sendMessage() {
    const prompt = input.trim();
    if (!prompt || isStreaming) {
      return;
    }

    const userMessage: DraftMessage = {
      id: `draft-user-${Date.now()}`,
      role: "user",
      content: prompt
    };
    const assistantId = `draft-assistant-${Date.now()}`;
    const assistantMessage: DraftMessage = {
      id: assistantId,
      role: "assistant",
      content: "",
      pending: true
    };
    let assistantContent = "";

    setInput("");
    setStreamError(undefined);
    setIsStreaming(true);
    setDraftMessages((current) => [...current, userMessage, assistantMessage]);

    try {
      const result = await streamChat(
        { conversationId: selectedConversationId, message: prompt },
        (token) => {
          assistantContent += token;
          setDraftMessages((current) =>
            current.map((message) =>
              message.id === assistantId
                ? { ...message, content: `${message.content}${token}`, pending: false }
                : message
            )
          );
        }
      );

      if (!selectedConversationId) {
        setSelectedConversationId(result.conversationId);
      }
      const createdAt = new Date().toISOString();
      queryClient.setQueryData<Message[]>(["messages", result.conversationId], (current) => {
        if (current && current.length > 0) {
          return current;
        }
        return [
          {
            id: userMessage.id,
            conversation_id: result.conversationId,
            role: "user",
            content: prompt,
            created_at: createdAt
          },
          {
            id: result.messageId ?? assistantId,
            conversation_id: result.conversationId,
            role: "assistant",
            content: assistantContent,
            created_at: createdAt
          }
        ];
      });
      setDraftMessages([]);
      await queryClient.invalidateQueries({ queryKey: ["conversations"] });
      await queryClient.invalidateQueries({ queryKey: ["messages", result.conversationId] });
    } catch (error) {
      setStreamError(error instanceof Error ? error.message : "Failed to send message");
      setDraftMessages((current) =>
        current.map((message) =>
          message.id === assistantId
            ? { ...message, content: message.content || "The assistant response failed.", pending: false }
            : message
        )
      );
    } finally {
      setIsStreaming(false);
    }
  }

  const activeError =
    streamError ??
    (conversationsQuery.error instanceof Error ? conversationsQuery.error.message : undefined) ??
    (messagesQuery.error instanceof Error ? messagesQuery.error.message : undefined);

  return (
    <div className="flex h-dvh overflow-hidden bg-panel text-ink">
      <div className="hidden md:block">
        <Sidebar
          conversations={conversationsQuery.data ?? []}
          selectedId={selectedConversationId}
          isLoading={conversationsQuery.isLoading}
          onSelect={(id) => {
            setSelectedConversationId(id);
            setDraftMessages([]);
            setStreamError(undefined);
          }}
          onNewChat={resetForNewChat}
          onClose={() => setSidebarOpen(false)}
        />
      </div>

      {sidebarOpen ? (
        <div className="fixed inset-0 z-30 md:hidden">
          <button
            type="button"
            aria-label="Close sidebar overlay"
            className="absolute inset-0 bg-black/35"
            onClick={() => setSidebarOpen(false)}
          />
          <div className="relative h-full w-80 max-w-[86vw]">
            <Sidebar
              conversations={conversationsQuery.data ?? []}
              selectedId={selectedConversationId}
              isLoading={conversationsQuery.isLoading}
              onSelect={(id) => {
                setSelectedConversationId(id);
                setDraftMessages([]);
                setStreamError(undefined);
                setSidebarOpen(false);
              }}
              onNewChat={resetForNewChat}
              onClose={() => setSidebarOpen(false)}
            />
          </div>
        </div>
      ) : null}

      <main className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-16 shrink-0 items-center justify-between border-b border-line bg-panel/95 px-3 backdrop-blur sm:px-5">
          <div className="flex min-w-0 items-center gap-2">
            <button
              type="button"
              aria-label="Open sidebar"
              className="rounded-md p-2 text-neutral-700 hover:bg-white md:hidden"
              onClick={() => setSidebarOpen(true)}
            >
              <Menu className="h-5 w-5" />
            </button>
            <div className="min-w-0">
              <p className="truncate text-sm font-semibold">
                {selectedConversationId ? "Conversation" : "New chat"}
              </p>
              <p className="truncate text-xs text-neutral-500">
                {isStreaming ? "Streaming response" : "Ready"}
              </p>
            </div>
          </div>
          <div className="rounded-full border border-line bg-white px-3 py-1 text-xs text-neutral-600">
            OpenRouter model
          </div>
        </header>

        <div className="min-h-0 flex-1 overflow-y-auto">
          <Transcript
            messages={messages}
            isLoading={messagesQuery.isLoading && messages.length === 0}
            error={activeError}
          />
        </div>

        <Composer
          value={input}
          disabled={isStreaming}
          onChange={setInput}
          onSubmit={sendMessage}
        />
      </main>
    </div>
  );
}
