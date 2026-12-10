import { ArrowLeft } from "@phosphor-icons/react";
import type { ReactNode } from "react";

import bannerUrl from "@/assets/gatecrasher-banner.jpg";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/cn";

export const STEP_COUNT = 5;

interface WizardProps {
  /** 0 for the welcome page, which shows no progress. */
  step: number;
  title: string;
  description?: ReactNode;
  onBack?: () => void;
  onSkip?: () => void;
  primary: { label: string; onClick: () => void; disabled?: boolean };
  children?: ReactNode;
}

export function Wizard({
  step,
  title,
  description,
  onBack,
  onSkip,
  primary,
  children,
}: WizardProps) {
  return (
    <div className="flex h-full flex-col overflow-hidden bg-canvas">
      <div className="flex min-h-0 grow justify-center overflow-y-auto px-6 pt-12 pb-6">
        <div className="flex h-fit w-[680px] flex-col gap-7">
          {step === 0 && (
            <img
              src={bannerUrl}
              alt=""
              draggable={false}
              className="block h-[226px] w-full rounded-lg object-cover"
            />
          )}
          {step > 0 && (
            <div className="flex flex-col gap-2">
              <span className="text-13 font-medium text-fg-muted">
                Step {step} of {STEP_COUNT}
              </span>
              <div
                role="progressbar"
                aria-label="Setup progress"
                aria-valuenow={step}
                aria-valuemin={1}
                aria-valuemax={STEP_COUNT}
                className="flex gap-1.5"
              >
                {Array.from({ length: STEP_COUNT }, (_, index) => (
                  <span
                    key={index}
                    className={cn(
                      "h-1 flex-1 rounded-full",
                      index < step ? "bg-accent" : "bg-line-2",
                    )}
                  />
                ))}
              </div>
            </div>
          )}
          <div className="flex flex-col gap-2">
            <h1 className="m-0 font-display text-36 leading-10 font-bold text-fg">{title}</h1>
            {description && (
              <p className="m-0 text-15 leading-[22px] text-fg-muted">{description}</p>
            )}
          </div>
          <div className="flex flex-col gap-3">{children}</div>
        </div>
      </div>
      <div className="flex h-[72px] shrink-0 justify-center border-t border-line px-6">
        <div className="flex w-[680px] items-center justify-between">
          {onBack ? (
            <Button variant="ghost" icon={ArrowLeft} onClick={onBack}>
              Back
            </Button>
          ) : (
            <span />
          )}
          <div className="flex gap-2">
            {onSkip && (
              <Button variant="ghost" onClick={onSkip}>
                Skip
              </Button>
            )}
            <Button variant="primary" onClick={primary.onClick} disabled={primary.disabled}>
              {primary.label}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
