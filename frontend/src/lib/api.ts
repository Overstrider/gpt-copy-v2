import { z } from "zod";

const API_BASE_URL = process.env.NEXT_PUBLIC_API_BASE_URL ?? "http://localhost:8080";

const conversationSchema = z.object({
  id: z.string(),
  title: z.string(),
  created_at: z.string().optional(),
  updated_at: z.string().optional()
});

const messageSchema = z.object({
  id: z.string(),
  conversation_id: z.string(),
  role: z.enum(["user", "assistant", "system"]),
  content: z.string(),
  created_at: z.string().optional()
});

const streamTokenSchema = z
  .object({
    type: z.literal("token"),
    content: z.string().optional(),
    text: z.string().optional()
  })
  .refine((value) => value.content ?? value.text, "token content is required");

const streamDoneSchema = z.object({
  type: z.literal("done"),
  conversation_id: z.string(),
  message_id: z.string().optional()
});

const streamErrorSchema = z.object({
  type: z.literal("error"),
  error: z
    .object({
      message: z.string()
    })
    .or(z.string())
});

const streamEventSchema = z.union([
  streamTokenSchema,
  streamDoneSchema,
  streamErrorSchema
]);

export type Conversation = z.infer<typeof conversationSchema>;
export type Message = z.infer<typeof messageSchema>;

export type ChatRequest = {
  conversationId?: string;
  message: string;
};

export type StreamDone = {
  conversationId: string;
  messageId?: string;
};

export function validateConversations(value: unknown): Conversation[] {
  const result = z.array(conversationSchema).safeParse(value);
  if (!result.success) {
    throw new Error("Invalid API response: conversations");
  }
  return result.data;
}

function validateMessages(value: unknown): Message[] {
  const result = z.array(messageSchema).safeParse(value);
  if (!result.success) {
    throw new Error("Invalid API response: messages");
  }
  return result.data;
}

async function parseJsonResponse(response: Response): Promise<unknown> {
  if (!response.ok) {
    let message = `Request failed with ${response.status}`;
    try {
      const payload = await response.json();
      if (typeof payload?.error?.message === "string") {
        message = payload.error.message;
      }
    } catch {
      // Preserve the status-based error when the body is not JSON.
    }
    throw new Error(message);
  }

  return response.json();
}

export async function listConversations(): Promise<Conversation[]> {
  const payload = await parseJsonResponse(await fetch(`${API_BASE_URL}/api/conversations`));
  return validateConversations(payload);
}

export async function listMessages(conversationId: string): Promise<Message[]> {
  const payload = await parseJsonResponse(
    await fetch(`${API_BASE_URL}/api/conversations/${conversationId}/messages`)
  );
  return validateMessages(payload);
}

export async function parseStreamEvents(
  stream: ReadableStream<Uint8Array>,
  onToken: (token: string) => void
): Promise<StreamDone> {
  const reader = stream.getReader();
  const decoder = new TextDecoder();
  let buffer = "";
  let doneEvent: StreamDone | undefined;

  async function processLine(line: string) {
    if (!line.trim()) {
      return;
    }

    let payload: unknown;
    try {
      payload = JSON.parse(line);
    } catch {
      throw new Error("Invalid streaming response");
    }

    const event = streamEventSchema.safeParse(payload);
    if (!event.success) {
      throw new Error("Invalid streaming response");
    }

    if (event.data.type === "token") {
      onToken(event.data.content ?? event.data.text ?? "");
      return;
    }

    if (event.data.type === "error") {
      const value = event.data.error;
      throw new Error(typeof value === "string" ? value : value.message);
    }

    doneEvent = {
      conversationId: event.data.conversation_id,
      messageId: event.data.message_id
    };
  }

  while (true) {
    const result = await reader.read();
    if (result.done) {
      break;
    }

    buffer += decoder.decode(result.value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() ?? "";

    for (const line of lines) {
      await processLine(line);
    }
  }

  buffer += decoder.decode();
  if (buffer.trim()) {
    await processLine(buffer);
  }

  if (!doneEvent) {
    throw new Error("Streaming response ended before completion");
  }

  return doneEvent;
}

export async function streamChat(
  request: ChatRequest,
  onToken: (token: string) => void
): Promise<StreamDone> {
  const response = await fetch(`${API_BASE_URL}/api/chat/stream`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json"
    },
    body: JSON.stringify({
      conversation_id: request.conversationId,
      message: request.message
    })
  });

  if (!response.ok) {
    await parseJsonResponse(response);
  }

  if (!response.body) {
    throw new Error("Streaming response was empty");
  }

  return parseStreamEvents(response.body, onToken);
}
