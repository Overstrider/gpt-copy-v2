import { describe, expect, it } from "vitest";
import { parseStreamEvents, validateConversations } from "./api";

describe("api validation", () => {
  it("rejects malformed conversation responses", () => {
    expect(() => validateConversations([{ id: 1, title: null }])).toThrow(
      /Invalid API response/
    );
  });
});

describe("stream parser", () => {
  it("emits assistant tokens incrementally and returns done metadata", async () => {
    const stream = new ReadableStream<Uint8Array>({
      start(controller) {
        const encoder = new TextEncoder();
        controller.enqueue(encoder.encode('{"type":"token","content":"Hel"}\n{"type":"token"'));
        controller.enqueue(encoder.encode(',"content":"lo"}\n{"type":"done","conversation_id":"c1"}\n'));
        controller.close();
      }
    });

    const tokens: string[] = [];
    const done = await parseStreamEvents(stream, (token) => tokens.push(token));

    expect(tokens).toEqual(["Hel", "lo"]);
    expect(done).toEqual({ conversationId: "c1", messageId: undefined });
  });
});
