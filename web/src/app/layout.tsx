import type { Metadata } from "next";
import Link from "next/link";
import { Fraunces, IBM_Plex_Mono, Inter } from "next/font/google";

import ConnectWalletButton from "@/components/ConnectWalletButton";

import "./globals.css";

const fraunces = Fraunces({
  variable: "--font-fraunces",
  subsets: ["latin"],
  axes: ["opsz", "SOFT", "WONK"],
});

const inter = Inter({
  variable: "--font-inter",
  subsets: ["latin"],
});

const plexMono = IBM_Plex_Mono({
  variable: "--font-plex-mono",
  subsets: ["latin"],
  weight: ["400", "500"],
});

export const metadata: Metadata = {
  title: "web3 — Crowdfunding trên Stellar",
  description: "Tạo và ủng hộ chiến dịch gây quỹ trên Soroban (Stellar).",
};

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html
      lang="vi"
      className={`${fraunces.variable} ${inter.variable} ${plexMono.variable} h-full antialiased`}
    >
      <body className="flex min-h-full flex-col bg-background font-sans text-foreground">
        <header className="starfield flex min-h-14 items-center justify-between gap-4 border-b border-border px-4 py-2">
          <Link
            href="/"
            className="flex items-center gap-1.5 font-display text-lg font-semibold tracking-tight text-foreground"
          >
            <span className="text-accent">✦</span> web3
          </Link>
          <ConnectWalletButton />
        </header>
        <main className="flex flex-1 flex-col">{children}</main>
        <footer className="border-t border-border px-4 py-6 text-center text-xs text-muted">
          Chạy trên Stellar Testnet · Soroban smart contracts
        </footer>
      </body>
    </html>
  );
}
