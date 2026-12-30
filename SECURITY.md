# Rapportera ett problem med Seeberg Uninstaller

**Misstänker du en säkerhetsbrist?** Använd **Report a vulnerability** under [Security](https://github.com/HampusSE/seeberg-uninstaller/security) om knappen finns. Annars kan du [be om en privat kontaktväg](https://github.com/HampusSE/seeberg-uninstaller/issues/new) utan att beskriva felet. Vänta med detaljerna tills du har en privat kanal. [Så fungerar privat rapportering på GitHub](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).

För vanliga fel kan du [öppna ett ärende](https://github.com/HampusSE/seeberg-uninstaller/issues/new/choose). Ange appversion, Windows-version, vad du gjorde och vad som hände. Ersätt användarnamn, sökvägar och programnamn med exempel. Lägg aldrig ut registerexporter, avinstallationskommandon eller filer ur karantänen.

## Kontrollera filen innan du öppnar den

Hämta `SHA256SUMS.txt` från [samma utgåva](https://github.com/HampusSE/seeberg-uninstaller/releases) som filen. Öppna PowerShell i nedladdningsmappen och kör raden för din fil.

```powershell
Get-FileHash -LiteralPath .\Seeberg-Uninstaller-x64.zip -Algorithm SHA256
```

Jämför hela värdet under **Hash** med raden för samma filnamn. Kör inte filen om värdena skiljer sig. Kontrollsumman visar om filen stämmer med den publicerade kopian. Seebergs egna filer saknar kodsignatur.

## Reporting a problem

**For a security issue**, use **Report a vulnerability** under [Security](https://github.com/HampusSE/seeberg-uninstaller/security) if available. Otherwise, [ask for a private contact](https://github.com/HampusSE/seeberg-uninstaller/issues/new) without posting any details. Share the report only through a private channel.

For other bugs, [open an issue](https://github.com/HampusSE/seeberg-uninstaller/issues/new/choose) with your app and Windows versions, the steps you took and what happened. Use sample paths, usernames and app names. Keep registry exports, uninstall commands and quarantined files private.

To check a download, get `SHA256SUMS.txt` from the [same release](https://github.com/HampusSE/seeberg-uninstaller/releases). Run the matching [PowerShell command](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.utility/get-filehash) above. Compare all 64 characters with the entry for that filename. If the hashes differ, do not run the file. The checksum verifies a match to the published file. Seeberg’s own files are unsigned.
