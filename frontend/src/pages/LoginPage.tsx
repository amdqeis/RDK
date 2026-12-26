import { useEffect, useState } from "react";
import type { FormEvent } from "react";
import {
  ArrowLeft,
  Eye,
  EyeOff,
  Loader2,
} from "lucide-react";

import loginIllustrationSrc from "../assets/login-illustration.jpg";
import logoRdkSrc from "../assets/logo-rdk.png";
import { useToast } from "../components/ToastProvider";
import { api } from "../data/api";

type AuthView = "login" | "forgot";


function BrandMark() {
  return (
    <img
      src={logoRdkSrc}
      alt="Rumah DataKu Kelurahan Cipamokolan"
      width={760}
      height={497}
      decoding="async"
      className="h-14 sm:h-16 w-auto object-contain"
    />
  );
}

export function LoginPage() {
  const [view, setView] = useState<AuthView>("login");

  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [rememberMe, setRememberMe] = useState(false);
  const [showPassword, setShowPassword] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [shakeForm, setShakeForm] = useState(false);
  const showToast = useToast();


  useEffect(() => {
    document.title = "Login — Rumah Data Cipamokolan";
    let active = true;
    void api.me().then(() => {
      if (active) window.location.replace("/dashboard");
    }).catch(() => {
      // Unauthenticated visitor or unreachable backend: remain on login form silently.
    });
    return () => { active = false; };
  }, []);

  const showNotice = (msg: string) => {
    showToast({ kind: "success", title: msg });
  };

  const triggerError = (msg: string) => {
    setErrorMsg(msg);
    setShakeForm(false);
    window.requestAnimationFrame(() => {
      window.requestAnimationFrame(() => setShakeForm(true));
    });
  };

  const clearError = () => {
    if (errorMsg) setErrorMsg(null);
    if (shakeForm) setShakeForm(false);
  };

  const handleLoginSubmit = async (e: FormEvent) => {
    e.preventDefault();
    clearError();

    const trimmedUser = username.trim();
    if (!trimmedUser || !password) {
      triggerError("Masukkan nama pengguna dan kata sandi terlebih dahulu.");
      return;
    }

    setIsSubmitting(true);
    try {
      const profile = await api.login(trimmedUser, password, rememberMe);
      showNotice(`Berhasil masuk sebagai ${profile.username}.`);
      window.location.assign("/dashboard");
    } catch (error) {
      const status = (error as { status?: number }).status;
      triggerError(status === 401 ? "Nama pengguna atau kata sandi tidak sesuai." : error instanceof Error ? error.message : "Login gagal.");
    } finally {
      setIsSubmitting(false);
    }
  };

  const handleBackToLogin = () => {
    setView("login");
    setErrorMsg(null);
  };

  return (
    <div className="rdk-root relative min-h-screen w-full overflow-hidden bg-[#FFF4EA] text-[#4A2516] antialiased selection:bg-[#E85D24]/20 selection:text-[#B53014]">
      {/* FULL-WIDTH BACKGROUND ARTWORK */}
      <div className="pointer-events-none fixed inset-0 z-0 overflow-hidden bg-[#FFF4EA]">
        <div className="absolute inset-y-0 right-0 w-full lg:w-[66%]">
          <img
            src={loginIllustrationSrc}
            alt="Ilustrasi gouache Balai RW dan warga Kelurahan Cipamokolan, Kota Bandung"
            className="h-full w-full object-cover object-bottom"
          />

          <div
            className="absolute inset-0 hidden lg:block"
            style={{
              background:
                "linear-gradient(90deg, #FFF4EA 0%, rgba(255,244,234,0.96) 14%, rgba(255,244,234,0.72) 28%, rgba(255,244,234,0.22) 44%, rgba(255,244,234,0) 60%)",
            }}
          />
        </div>

        <div
          className="absolute inset-0 lg:hidden"
          style={{
            background:
              "linear-gradient(180deg, rgba(255,244,234,0.95) 0%, rgba(255,244,234,0.86) 62%, rgba(255,244,234,0.68) 100%)",
          }}
        />
      </div>

      {/* FOREGROUND SPLIT LAYER */}
      <div className="relative z-10 flex min-h-screen w-full">
        <div className="flex min-h-screen w-full flex-col justify-between px-6 py-8 sm:px-12 lg:w-[46%] lg:min-w-[440px] lg:max-w-[620px] lg:px-16 lg:py-10">
          {/* Spacer to keep form vertically centered */}
          <div aria-hidden="true" />

          {/* Center Form Container */}
          <main className="mx-auto my-10 w-full max-w-[380px]">
            <div className="mb-7">
              <BrandMark />
            </div>

            {view === "login" && (
              <>
                <div className="mb-7">
                  <h1 className="rdk-serif text-[32px] font-medium leading-[1.12] tracking-[-0.015em] text-[#B53014]">
                    Masuk Akun
                  </h1>
                </div>

                <form
                  onSubmit={handleLoginSubmit}
                  onAnimationEnd={() => setShakeForm(false)}
                  className={`space-y-4 ${shakeForm ? "rdk-auth-shake" : ""}`}
                  noValidate
                >
                  <div className="space-y-1.5">
                    <label
                      htmlFor="rdk-username"
                      className="block pl-1 text-xs font-medium text-[#633C2C]"
                    >
                      Nama pengguna
                    </label>
                    <input
                      id="rdk-username"
                      name="username"
                      type="text"
                      autoComplete="username"
                      autoCapitalize="none"
                      spellCheck={false}
                      value={username}
                      onChange={(e) => {
                        setUsername(e.target.value);
                        clearError();
                      }}
                      placeholder="rw11"
                      className={`h-12 w-full rounded-full border bg-white px-5 text-sm text-[#4A2516] placeholder-[#633C2C]/45 outline-none transition focus:ring-4 ${
                        errorMsg
                          ? "border-[#B91C1C]/55 focus:border-[#B91C1C] focus:ring-[#B91C1C]/10"
                          : "border-[#E85D24]/25 focus:border-[#E85D24] focus:ring-[#E85D24]/10"
                      }`}
                    />
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between px-1">
                      <label
                        htmlFor="rdk-password"
                        className="block text-xs font-medium text-[#633C2C]"
                      >
                        Kata sandi
                      </label>
                      <button
                        type="button"
                        onClick={() => {
                          clearError();
                          setView("forgot");
                        }}
                        className="text-xs font-medium text-[#6A3D2B] transition hover:text-[#B53014] cursor-pointer"
                      >
                        Lupa kata sandi?
                      </button>
                    </div>
                    <div className="relative">
                      <input
                        id="rdk-password"
                        name="password"
                        type={showPassword ? "text" : "password"}
                        autoComplete="current-password"
                        value={password}
                        onChange={(e) => {
                          setPassword(e.target.value);
                          clearError();
                        }}
                        placeholder="Masukkan kata sandi"
                        className={`h-12 w-full rounded-full border bg-white pl-5 pr-12 text-sm text-[#4A2516] placeholder-[#633C2C]/45 outline-none transition focus:ring-4 ${
                          errorMsg
                            ? "border-[#B91C1C]/55 focus:border-[#B91C1C] focus:ring-[#B91C1C]/10"
                            : "border-[#E85D24]/25 focus:border-[#E85D24] focus:ring-[#E85D24]/10"
                        }`}
                      />
                      <button
                        type="button"
                        onClick={() => setShowPassword((prev) => !prev)}
                        aria-label={
                          showPassword ? "Sembunyikan kata sandi" : "Tampilkan kata sandi"
                        }
                        className="absolute right-3.5 top-1/2 flex h-8 w-8 -translate-y-1/2 items-center justify-center rounded-full text-[#633C2C]/75 transition hover:bg-[#E85D24]/[0.08] hover:text-[#B53014] cursor-pointer"
                      >
                        {showPassword ? (
                          <Eye className="h-4 w-4" strokeWidth={1.75} />
                        ) : (
                          <EyeOff className="h-4 w-4" strokeWidth={1.75} />
                        )}
                      </button>
                    </div>
                    {errorMsg && (
                      <p role="alert" className="pl-2 pt-0.5 text-[11.5px] leading-snug text-[#B91C1C]">
                        {errorMsg}
                      </p>
                    )}
                  </div>

                  <label className="flex items-center gap-2.5 pl-1 pt-0.5 text-xs text-[#633C2C] cursor-pointer select-none">
                    <input
                      type="checkbox"
                      checked={rememberMe}
                      onChange={(e) => setRememberMe(e.target.checked)}
                      className="h-4 w-4 rounded accent-[#E85D24]"
                    />
                    <span>Ingat perangkat ini</span>
                  </label>

                  <div className="pt-1">
                    <button
                      type="submit"
                      disabled={isSubmitting}
                      style={{
                        background:
                          "linear-gradient(95deg, #F06D2F 0%, #E85D24 55%, #D14716 100%)",
                      }}
                      className="flex h-12 w-full items-center justify-center gap-2 rounded-full px-6 text-sm font-medium text-white shadow-[0_10px_28px_rgba(232,93,36,0.28)] transition hover:-translate-y-[1px] hover:brightness-95 active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-60 cursor-pointer"
                    >
                      {isSubmitting ? (
                        <>
                          <Loader2 className="h-4 w-4 animate-spin" strokeWidth={1.85} />
                          <span>Memverifikasi...</span>
                        </>
                      ) : (
                        <span>Masuk</span>
                      )}
                    </button>
                  </div>
                </form>
              </>
            )}

            {view === "forgot" && (
              <div role="status" className="rounded-2xl border border-[#E85D24]/20 bg-[#FFFBF7] p-4 text-sm text-[#633C2C]">
                Pemulihan kata sandi belum tersedia. Hubungi administrator untuk bantuan.
              </div>
            )}

          </main>

          {/* Bottom-left navigation link */}
          <div>
            {view === "login" ? (
              <a
                href="/"
                className="group inline-flex items-center gap-2 text-xs font-medium text-[#6A3D2B] transition hover:text-[#B53014]"
              >
                <ArrowLeft
                  className="h-3.5 w-3.5 transition-transform group-hover:-translate-x-0.5"
                  strokeWidth={1.8}
                />
                <span>Kembali ke beranda</span>
              </a>
            ) : (
              <button
                type="button"
                onClick={handleBackToLogin}
                className="group inline-flex items-center gap-2 text-xs font-medium text-[#6A3D2B] transition hover:text-[#B53014] cursor-pointer"
              >
                <ArrowLeft
                  className="h-3.5 w-3.5 transition-transform group-hover:-translate-x-0.5"
                  strokeWidth={1.8}
                />
                <span>Kembali ke halaman masuk</span>
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
