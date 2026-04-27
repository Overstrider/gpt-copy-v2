import { expect, test } from "@playwright/test";

test("sends a message and renders the streamed assistant response", async ({ page }) => {
  await page.route("**/api/conversations", async (route) => {
    if (route.request().method() === "GET") {
      await route.fulfill({
        contentType: "application/json",
        body: JSON.stringify([])
      });
      return;
    }

    await route.fallback();
  });

  await page.route("**/api/chat/stream", async (route) => {
    await route.fulfill({
      contentType: "application/x-ndjson",
      body:
        '{"type":"token","content":"Mocked "}\n' +
        '{"type":"token","content":"assistant reply."}\n' +
        '{"type":"done","conversation_id":"c1"}\n'
    });
  });

  await page.goto("/");
  await page.getByPlaceholder("Message GPT Copy").fill("Summarize the app");
  await page.getByRole("button", { name: /send message/i }).click();

  await expect(page.getByText("Summarize the app")).toBeVisible();
  await expect(page.getByText("Mocked assistant reply.")).toBeVisible();
});
