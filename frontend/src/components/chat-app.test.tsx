import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { ChatApp } from "./chat-app";
import * as api from "@/lib/api";

function renderChat() {
  const client = new QueryClient({
    defaultOptions: {
      queries: { retry: false },
      mutations: { retry: false }
    }
  });

  return render(
    <QueryClientProvider client={client}>
      <ChatApp />
    </QueryClientProvider>
  );
}

describe("ChatApp", () => {
  it("renders an empty transcript before the first message", async () => {
    vi.spyOn(api, "listConversations").mockResolvedValue([]);

    renderChat();

    expect(await screen.findByText("Start a conversation")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /send message/i })).toBeDisabled();
  });

  it("appends user text and streamed assistant text when a prompt is sent", async () => {
    vi.spyOn(api, "listConversations").mockResolvedValue([]);
    vi.spyOn(api, "streamChat").mockImplementation(async (_request, onToken) => {
      onToken("A concise ");
      onToken("answer.");
      return { conversationId: "c1", messageId: "m2" };
    });

    renderChat();

    await userEvent.type(await screen.findByPlaceholderText("Message GPT Copy"), "Explain this repo");
    await userEvent.click(screen.getByRole("button", { name: /send message/i }));

    expect(screen.getByText("Explain this repo")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("A concise answer.")).toBeInTheDocument());
  });

  it("shows a validation error from malformed backend data", async () => {
    vi.spyOn(api, "listConversations").mockRejectedValue(
      new Error("Invalid API response: conversations")
    );

    renderChat();

    expect(await screen.findByText("Invalid API response: conversations")).toBeInTheDocument();
  });
});
