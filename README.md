# Seeberg Uninstaller

**Svenska** · [English](README.en.md)

Har du redan avinstallerat ett program men hittar fortfarande en mapp med samma namn? I Seeberg Uninstaller kan du söka efter rester, se var de ligger och välja vad du vill flytta till karantän.

**[Hämta för Windows x64 (ZIP)](https://github.com/HampusSE/seeberg-uninstaller/releases/latest/download/Seeberg-Uninstaller-x64.zip)** · [Se alla steg](docs/bilder.md) · [Kontrollsummor](https://github.com/HampusSE/seeberg-uninstaller/releases/latest/download/SHA256SUMS.txt)

**Fyra träffar efter Atlas Studio. Vilka vill du behålla?** I exemplet får mappen i Roaming ligga kvar. Jag har markerat mappen i Local och en registernyckel. Den delade mappen i Program Files är skyddad.

<a href="docs/bilder.md"><picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/demo.png"><img width="100%" src="docs/demo.webp" alt="Sök efter det påhittade programmet Atlas Studio, markera två av fyra träffar och granska sökvägarna."></picture></a>

## Ta bort ett program

Packa upp ZIP-filen och öppna **Seeberg Uninstaller.exe** som vanlig användare. Appen är portabel och saknar kodsignatur. Windows kan därför visa okänd utgivare.

1. Tryck **Ctrl + F** och sök på programnamn, utgivare eller version. Klicka på raden för att se [vilket kommando som kommer att köras](docs/command.png).
2. Spara det du vill behålla. Väljer du **Avinstallera** tar programmets egen avinstallerare eller Windows Installer över. Den kan radera användardata.
3. När avinstallationen är klar kan du granska eventuella rester. Från början är allt omarkerat. Välj de poster du känner igen, klicka på **Granska valda** och kontrollera sökvägarna innan du väljer **Flytta till karantän**.

Är programmet redan borta? Välj **Sök rester** och skriv det exakta programnamnet. En namnträff kan tillhöra ett annat program. Låt posten ligga kvar om du är osäker.

## Få tillbaka en mapp eller registernyckel

Öppna **Karantän**, välj en post och klicka på **Återställ**. Filer i karantän tar fortfarande plats på disken. Du väljer själv när du vill radera dem permanent.

[![Karantänen kan återställa det du själv har flyttat dit. Den kan inte återställa programmet eller data som avinstalleraren tog bort.](docs/quarantine.sv.png)](docs/restore.png)

## Windows-appar och optimering

Under **Windows-appar** kan du ta bort utvalda appar för ditt eget konto. Det kan även ta bort appens lokala data. På fliken **Optimering** kan du ändra tre [inställningar för rörelser och menyer](docs/effects.png) var för sig.

[Så fungerar sökningen](docs/teknik.md) · [Bygg med Rust](docs/build.md) · [Rapportera problem](SECURITY.md) · [MIT-licens](LICENSE) · [Tredjepartslicenser](THIRD-PARTY.txt)
