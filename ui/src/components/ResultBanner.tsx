import mascotYay from "../assets/brand/mascot-yay.svg";
import { IconClose } from "./Icons";

export type BannerState = {
  text: string;
  tone: "success" | "info" | "error";
};

type ResultBannerProps = {
  banner: BannerState;
  onDismiss: () => void;
};

export function ResultBanner({ banner, onDismiss }: ResultBannerProps) {
  return (
    <div
      className={"result-banner " + banner.tone}
      role={banner.tone === "error" ? "alert" : "status"}
    >
      {banner.tone === "success" && (
        <img src={mascotYay} alt="" className="card-mascot banner-mascot" />
      )}
      <div className="result-banner-body">
        <span className="result-banner-text">{banner.text}</span>
      </div>
      <button
        type="button"
        className="round-icon-btn"
        aria-label="Dismiss message"
        onClick={onDismiss}
      >
        <IconClose size={15} />
      </button>
    </div>
  );
}
