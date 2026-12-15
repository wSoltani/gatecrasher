import { useState } from "react";

import { useGame } from "@/app/context";
import { useLibraryActions } from "@/app/library";
import { type PatchOffer, useUi } from "@/app/store";
import { Button } from "@/components/ui/button";
import { Dialog } from "@/components/ui/dialog";
import { ErrorBlock, Progress } from "@/components/ui/surfaces";
import { toast } from "@/components/ui/toast";
import { errorText, fixDone, fixLabel, STEAM_TEXTURES } from "@/lib/copy";
import { bytesOf, storeName } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import type { ErrorReport, Fix } from "@/lib/types";

import { usePatchProgress } from "./patch";

function Offer({ offer }: { offer: PatchOffer }) {
  const game = useGame();
  const close = useUi((state) => state.closePatchOffer);
  const { show } = useLibraryActions();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<ErrorReport | null>(null);
  const [progress, forget] = usePatchProgress(offer.key);
  const fix: Fix = { kind: "patchTextures", ...offer };

  const patch = async () => {
    setBusy(true);
    setFailure(null);
    forget();
    try {
      const { library } = await call("apply_fix", { gameId: game.id, fix });
      show(library);
      toast(fixDone(fix, { target: null }));
      close();
    } catch (error) {
      setFailure(reportOf(error));
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && !busy && close()}
      width={520}
      dismissible={false}
      title={`Patch this mod for ${storeName(game.store)}?`}
      description={offer.title}
      footer={
        <>
          <Button variant="ghost" onClick={close} disabled={busy}>
            Not now
          </Button>
          <Button variant="primary" onClick={() => void patch()} disabled={busy}>
            {busy ? "Patching…" : fixLabel(fix)}
          </Button>
        </>
      }
    >
      <p className="m-0 text-14 leading-5 text-fg-2" data-selectable>
        This mod is built for the Steam version’s texture files. {STEAM_TEXTURES}
      </p>
      {busy ? (
        <div className="flex flex-col gap-2" role="status">
          <div className="flex items-center justify-between text-13 leading-[18px] text-fg-2">
            <span>Patching</span>
            {progress && (
              <span className="text-fg-muted tabular-nums">
                {bytesOf(progress.done, progress.total)}
              </span>
            )}
          </div>
          <Progress
            value={((progress?.done ?? 0) / Math.max(progress?.total ?? 0, 1)) * 100}
            label="Patch progress"
          />
        </div>
      ) : (
        <p className="m-0 text-13 leading-[18px] text-fg-muted">
          You can also patch it later from Checks.
        </p>
      )}
      {failure && <ErrorBlock>{errorText(failure)}</ErrorBlock>}
    </Dialog>
  );
}

/** Asks, after an install, whether to patch a mod that is built for Steam's texture files. */
export function PatchOfferDialog() {
  const offer = useUi((state) => state.patchOffers[0]);
  return offer ? <Offer key={offer.key} offer={offer} /> : null;
}
