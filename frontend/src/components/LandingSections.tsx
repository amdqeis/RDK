const TENTANG_HIGHLIGHTS = [
  { label: "Pencatatan Real-Time", value: "Pembaruan data per kartu keluarga" },
  { label: "Keamanan Privasi", value: "Akses terkelola oleh pengurus resmi" },
  { label: "Laporan Siap Pakai", value: "Rekap otomatis bulanan & tahunan" },
];

export function LandingSections() {
  return (
    <div className="relative z-[10] w-full bg-[var(--rdk-canvas)] text-[#4A2516] select-text">
      {/* TENTANG RDK */}
      <section
        id="tentang"
        aria-labelledby="rdk-tentang-heading"
        className="border-t border-[#4A2516]/12 scroll-mt-10"
      >
        <div className="max-w-[1440px] mx-auto px-6 sm:px-10 md:px-12 lg:px-16 py-20 sm:py-24">
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-10 lg:gap-14 items-start">
            <div className="lg:col-span-5">
              <h2
                id="rdk-tentang-heading"
                className="rdk-serif text-[30px] sm:text-[36px] font-medium leading-[1.15] tracking-[-0.015em] text-[#B53014]"
              >
                Satu Rumah, Data Akurat
              </h2>
              <p className="mt-4 text-[14px] sm:text-[14.5px] leading-[1.65] text-[#633C2C] max-w-[420px]">
                Rumah Data Keluarga menjadi pusat pencatatan dan pemantauan perkembangan remaja
                berbasis kartu keluarga untuk RW 01–12 Kelurahan Cipamokolan.
              </p>
            </div>

            <dl className="lg:col-span-7 divide-y divide-[#4A2516]/12 border-t border-b border-[#4A2516]/12">
              {TENTANG_HIGHLIGHTS.map((row) => (
                <div
                  key={row.label}
                  className="py-5 flex flex-col sm:flex-row sm:items-baseline justify-between gap-1 sm:gap-6"
                >
                  <dt className="text-[14px] font-semibold text-[#4A2516]">{row.label}</dt>
                  <dd className="text-[13.5px] text-[#2B7A62] sm:text-right">{row.value}</dd>
                </div>
              ))}
            </dl>
          </div>
        </div>
      </section>
    </div>
  );
}
