import { useMutation } from "@tanstack/react-query";

import { useApp, useGame } from "@/app/context";
import { showError } from "@/app/library";
import { StoreBadge } from "@/components/ui/badges";
import { Button } from "@/components/ui/button";
import { Radio, RadioGroup } from "@/components/ui/choice";
import { ErrorBlock } from "@/components/ui/surfaces";
import { Mono } from "@/components/ui/text";
import { errorText } from "@/lib/copy";
import { editionName, storeName, time } from "@/lib/format";
import { call, reportOf } from "@/lib/ipc";
import { isMac } from "@/lib/platform";
import type { WriteMethod } from "@/lib/types";

import { Group, StatusLine } from "../parts";

const FILES: Record<WriteMethod, string> = {
  user: "XComModOptions.ini",
  default: "DefaultModOptions.ini",
};
const SWITCH_TO: Record<WriteMethod, string> = {
  user: "Write to my user settings",
  default: "Write to the game folder",
};

export function ConfigSection() {
  const game = useGame();
  const { updateGame } = useApp();
  const test = useMutation({
    mutationFn: async () => ({
      tests: await call("test_writing", { gameId: game.id }),
      at: Date.now() / 1000,
    }),
  });

  const setMethod = (method: WriteMethod) => {
    test.reset();
    call("set_write_method", { gameId: game.id, method }).then(updateGame).catch(showError);
  };

  const method = game.writeMethod;
  const other: WriteMethod = method === "user" ? "default" : "user";
  const failure = test.data?.tests[method].error;
  const otherWorks = test.data && !test.data.tests[other].error;

  return (
    <>
      <div className="flex items-center gap-2 text-14 text-fg-2">
        <StoreBadge>{storeName(game.store)}</StoreBadge>
        {editionName(game.edition)}
      </div>
      <Group title="Where to write the mod list">
        <RadioGroup label="Where to write the mod list" value={method} onValueChange={setMethod}>
          <Radio
            value="user"
            label="Write to my user settings (recommended)"
            description={`XComModOptions.ini in ${isMac ? "the game’s settings folder" : "Documents\\My Games"}. The game folder stays untouched.`}
          />
          <Radio
            value="default"
            label="Write to the game folder"
            description="DefaultModOptions.ini in the game’s Config folder. Use this if the game ignores your user settings."
          />
        </RadioGroup>
      </Group>
      <div className="flex items-center gap-3">
        <Button disabled={test.isPending} onClick={() => test.mutate()}>
          Test now
        </Button>
        {test.isError && <StatusLine tone="bad">{errorText(reportOf(test.error))}</StatusLine>}
        {test.data && !failure && (
          <StatusLine>
            Wrote and read back <Mono className="text-13 text-fg">{FILES[method]}</Mono> at{" "}
            {time(test.data.at)}
          </StatusLine>
        )}
      </div>
      {failure && (
        <ErrorBlock
          actions={
            <>
              {otherWorks && (
                <Button size="sm" onClick={() => setMethod(other)}>
                  {SWITCH_TO[other]}
                </Button>
              )}
              <Button variant="ghost" size="sm" onClick={() => test.mutate()}>
                Test again
              </Button>
            </>
          }
        >
          Couldn’t write {FILES[method]}. {errorText(failure)}
        </ErrorBlock>
      )}
    </>
  );
}
