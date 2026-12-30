# Vad hittar Seeberg Uninstaller?

[Programmet](../README.md) · [Bildguide](bilder.md) · [Bygg och testa](build.md)

**Sök rester** utgår från programnamnet. Om två program heter likadant kan de ge samma träff. Kontrollera sökvägen och innehållet innan du flyttar något. Ett namn räcker inte för att avgöra vem som äger en fil.

## Programlistan

[Programlistan](../src/inventory.rs) läser avinstallationsposter för ditt konto och [båda registervyerna](https://learn.microsoft.com/en-us/windows/win32/winprog64/accessing-an-alternate-registry-view) för datorn. Namnlösa poster, systemkomponenter, uppdateringar och låsta poster filtreras bort. [Storleken är uppskattad och datumet kan avse en uppdatering](https://learn.microsoft.com/en-us/windows/win32/msi/uninstall-registry-key).

Du kan sortera på program, utgivare, datum eller storlek. Vid lika värden avgör först programnamnet, sedan registervyn och nyckeln ordningen.

Appen [kontrollerar avinstallationskommandot](../src/uninstall.rs) igen när du bekräftar. För MSI använder den en validerad produktkod och ber [Windows Installer](https://learn.microsoft.com/en-us/windows/win32/msi/standard-installer-command-line-options) att inte starta om automatiskt. Om kommandot inte kan kontrolleras kan du öppna **Installerade appar** i Windows. Kontrollera utgivaren även när sökvägen stämmer.

## Var söker appen?

När avinstalleraren är klar och registerposten har försvunnit kan appen [söka efter rester](../src/remnants.rs). Efter en omstart kan du också starta sökningen manuellt.

- Mappar under Local, LocalLow, Roaming, lokala program, Start-menyn, ProgramData och Program Files.
- Nycklar under `Software` i HKCU och HKLM.
- I vissa fall namn utan versionsnummer eller arkitektur, mappar under utgivarens namn och programmets egen installationsmapp.

Delade systemplatser och möjliga konflikter med andra program är skyddade. Sökningen hoppar över länkar och kopplingspunkter. Den går igenom högst 50 000 filsystemobjekt eller 5 000 nycklar per träff. Tjänster, drivrutiner, schemalagda aktiviteter och allmänna dokumentmappar lämnas ifred. Det kan alltså finnas rester som inte syns i listan.

## Var finns karantänen?

Behåll `%LOCALAPPDATA%\Seeberg Uninstaller\Karantän` så länge du vill kunna återställa något. Varje post har ett eget `item.json` med ursprunglig plats och uppgifter om innehållet.

| Typ | Vad som händer |
| --- | --- |
| Mapp eller fil | Flyttas på samma volym till `Karantän\<id>\saved`. Filerna tar fortfarande plats på disken. |
| Registernyckel för ditt konto | [Byter namn på samma plats](https://learn.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regrenamekey) till `SeebergVault-<id>`. |

[Återställning](../src/vault.rs) skriver inte över en befintlig fil eller nyckel. Om en flytt avbryts kan redan flyttade poster återställas var för sig. Permanent radering kräver en egen bekräftelse. Karantänen töms aldrig automatiskt och innehåller inga säkerhetskopior av det som tillverkarens avinstallerare har raderat.

## Windows-appar och optimering

**Windows-appar** visar installerade appar ur [en lista med 21 paketfamiljer](../src/packages.rs). Windows tar bort ett paket i taget [för det inloggade kontot](https://learn.microsoft.com/en-us/uwp/api/windows.management.deployment.packagemanager.removepackageasync). Om appen fortfarande finns i Microsoft Store kan du ofta hämta den igen. Lokala appdata kan försvinna vid borttagningen.

**Optimering** använder [Windows inställningar för visuella effekter](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfoa). Kontrollera nuvarande och nytt läge innan du ändrar hur fönster, kontroller eller menyer animeras. [Koden](../src/tweaks.rs) läser tillbaka inställningen efter ändringen.

## Kortkommandon

| Tangent | Funktion |
| --- | --- |
| Ctrl + F eller Ctrl + K | Gå till sökrutan |
| Ctrl + 1–4 | Byt flik |
| ↑ ↓, Home, End, Page Up, Page Down | Flytta markeringen |
| Enter eller blanksteg | Öppna en rad eller markera en träff |
| ← → | Bläddra i långa kommandon |
| Esc | Gå tillbaka eller rensa sökningen |
| F5 | Läs in aktuell flik på nytt |

Arbetsgången har inspirerats av [Revo Uninstallers manual](https://www.revouninstaller.com/online-manual/uninstaller/) och urvalet av inställningar av [WinUtil](https://github.com/ChrisTitusTech/winutil).
