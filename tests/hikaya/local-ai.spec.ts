import { test, expect, type Page } from "@playwright/test";
import { mockTauri } from "./tauri-mock";

const openLearning = async (page: Page) => {
  await page.goto("/");
  await page.getByText("Learning", { exact: true }).click();
  await expect(page.getByText("AI on this computer")).toBeVisible();
};

test.describe("AI on this computer", () => {
  test("downloads with progress, then cleans up with it", async ({ page }) => {
    await mockTauri(page, { settings: { post_process_enabled: false } });
    await openLearning(page);
    await expect(page.getByText(/Not downloaded yet: 2\.5 GB/)).toBeVisible();

    await page.getByRole("button", { name: "Download the AI" }).click();
    await page.evaluate(() =>
      (window as any).__HIKAYA_MOCK__.emit("hikaya-local-ai-progress", {
        done: 1_267_685_882,
        total: 2_535_371_763,
      }),
    );
    await expect(page.getByRole("progressbar")).toHaveAttribute(
      "aria-valuenow",
      "50",
    );
    await expect(page.getByText(/1\.3 of 2\.5 GB downloaded/)).toBeVisible();

    await page.evaluate(() =>
      (window as any).__HIKAYA_MOCK__.state.finishInstall(),
    );
    await expect(
      page.getByText(/In use for cleanup, command mode and summaries/),
    ).toBeVisible();
    await expect(page.getByRole("progressbar")).toHaveCount(0);
  });

  test("when another provider is set up, it waits to be chosen", async ({
    page,
  }) => {
    await mockTauri(page, {
      settings: {
        post_process_enabled: true,
        post_process_provider_id: "custom",
      },
    });
    await page.addInitScript(() => {
      (window as any).__HIKAYA_MOCK__.state.localAi.installed = true;
    });
    await openLearning(page);
    await expect(
      page.getByText("Downloaded. Cleanup uses another provider for now."),
    ).toBeVisible();
    await page.getByRole("button", { name: "Use it for cleanup" }).click();
    await expect(
      page.getByText(/In use for cleanup, command mode and summaries/),
    ).toBeVisible();
    const calls = await page.evaluate(() =>
      (window as any).__HIKAYA_MOCK__.state.calls.map((c: any) => c.cmd),
    );
    expect(calls).toContain("hikaya_local_ai_use");
  });

  test("is in French for a French system", async ({ page }) => {
    await mockTauri(page, {
      locale: "fr-FR",
      settings: { post_process_enabled: false, app_language: "fr" },
    });
    await page.goto("/");
    await page.getByText("Apprentissage", { exact: true }).click();
    await expect(page.getByText("IA sur cet ordinateur")).toBeVisible();
    await expect(
      page.getByText(/Pas encore téléchargée : 2,5 Go/),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Télécharger l’IA" }),
    ).toBeVisible();
  });
});

test("a download can be cancelled and started again", async ({ page }) => {
  await mockTauri(page, { settings: { post_process_enabled: false } });
  await openLearning(page);
  await page.getByRole("button", { name: "Download the AI" }).click();
  await expect(page.getByRole("progressbar")).toBeVisible();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("progressbar")).toHaveCount(0);
  await expect(page.getByText(/resumes where it left off/)).toBeVisible();
  const calls = await page.evaluate(() =>
    (window as any).__HIKAYA_MOCK__.state.calls.map((c: any) => c.cmd),
  );
  expect(calls).toContain("hikaya_local_ai_cancel");
  await expect(
    page.getByRole("button", { name: "Download the AI" }),
  ).toBeVisible();
});

test.describe("Offer on the main screen", () => {
  test("is shown until downloaded or dismissed", async ({ page }) => {
    await mockTauri(page, { settings: { post_process_enabled: false } });
    await page.goto("/");
    await expect(page.getByText("AI on this computer")).toBeVisible();
    await page.getByRole("button", { name: "Not now" }).click();
    await expect(page.getByText("AI on this computer")).toHaveCount(0);
    await page.reload();
    await expect(page.getByRole("button", { name: "Not now" })).toHaveCount(0);
  });

  test("is not shown to someone who cleans up with another provider", async ({
    page,
  }) => {
    await mockTauri(page, {
      settings: {
        post_process_enabled: true,
        post_process_provider_id: "custom",
      },
    });
    await page.goto("/");
    await expect(page.getByText("Learning", { exact: true })).toBeVisible();
    await expect(page.getByText("AI on this computer")).toHaveCount(0);
  });

  test("the Learning screen shows the panel once", async ({ page }) => {
    await mockTauri(page, { settings: { post_process_enabled: false } });
    await openLearning(page);
    await expect(page.getByText("AI on this computer")).toHaveCount(1);
  });
});
