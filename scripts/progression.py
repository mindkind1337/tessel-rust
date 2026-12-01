"""Render the French GitHub status page from the plan and dated board snapshot."""
import json
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
plan = json.loads((root / "PARITY_PLAN.json").read_text(encoding="utf-8"))
board = json.loads((root / "docs/parity/board.json").read_text(encoding="utf-8"))
states = {"To do": "À faire", "Doing": "En cours", "Review": "En revue", "Done": "Terminée",
          "done": "Terminé", "doing": "En cours", "delayed": "En retard", "todo": "À faire"}
counts = board["counts"]
done = counts["Done"]
total = sum(counts.values())
domains = {s["domain"] for s in plan["scenarios"]}
visual = list(plan["visual_checkpoint"].values())
compared = sum(state in {"compared", "verified"} for state in visual)
verified = visual.count("verified")
scenarios = plan["scenarios"]
certified = sum(s["parity_verified"] for s in scenarios)
scenario_rate = f"{certified / len(scenarios):.1%}" if scenarios else "—"
lines = ["# Conversion de Tessel en Rust", "", f"Suivi du {board['date']} · Début le 2 novembre 2026.",
         "", "| Indicateur | Progression |", "|---|---|",
         f"| Cartes clôturées dans le tableau de Hopper | {done}/{total} ({100*done/total:.1f} %) |",
         f"| Domaines avec un premier inventaire de scénarios | {len(domains)}/{len(plan['domains'])} ({100*len(domains)/len(plan['domains']):.0f} %) |",
         f"| Parcours inventoriés avec parité vérifiée | {certified}/{len(scenarios)} ({scenario_rate}) |",
         f"| Écrans comparés à taille égale (Vue et GPUI) | {compared}/{len(visual)} ({100*compared/len(visual):.0f} %) |",
         f"| Écrans entièrement validés | {verified}/{len(visual)} ({100*verified/len(visual):.0f} %) |",
         "| Conversion complète et identique à Vue | Pourcentage global en attente de l’inventaire exhaustif |",
         "", "Les cartes varient en taille et comprennent des travaux de suivi. Le taux de clôture mesure le tableau. "
         "Le pourcentage de parité dépend des scénarios vérifiés dans les deux versions.",
         "", "## Jalons", "", "| Livrable | Cible | État |", "|---|---|---|"]
for m in plan["milestones"]:
    lines.append(f"| {m['name']} | {m['target'] or 'À estimer'} | {states[m['state']]} |")
lines += ["", "## Dernière livraison", "", plan["reports"][-1]["completed"], "",
          plan["reports"][-1]["validation"], "", "## Travail ouvert", "",
          f"{len(board['open'])} cartes ouvertes au relevé. La colonne indique la dernière étape enregistrée. "
          "Les cartes sans sous-étapes mesurées gardent leur état qualitatif.", "",
          "| Carte | Tâche | Progression |", "|---|---|---|"]
for row in board["open"]:
    lines.append(f"| {row['id']} | {row['title']} | {states[row['state']]} |")
lines += ["", "## Scénarios et critères restants", "",
          "[Cycle de vie de l’application](docs/parity/APP_LIFECYCLE.md) · [Outils des agents](docs/parity/AGENT_TOOLS.md) · [Identifiants et autorisations](docs/parity/CREDENTIAL_ACCESS.md) · [Partage en direct](docs/parity/LIVE_SHARE.md) · [Comptes, connecteurs et synchronisation](docs/parity/CONNECTORS_SYNC.md) · [Langue et accessibilité](docs/parity/LOCALIZATION_ACCESSIBILITY.md) · [Interface de l’application](docs/parity/APPLICATION_UI.md) · [Disposition](docs/parity/LAYOUT.md) · [Mode conception](docs/parity/BROWSER_DESIGN.md) · [Aperçus de documents](docs/parity/DOCUMENTS.md) · [Fichiers et éditeur](docs/parity/FILES_EDITOR.md) · [Terminaux](docs/parity/TERMINALS.md) · [Distribution et mises à jour](docs/parity/PACKAGING_UPDATE.md) · [Contrôle de version Git](docs/parity/GIT.md) · [Fichiers distants](docs/parity/REMOTE_FILES.md) · [Inventaire SSH](docs/parity/SSH.md) · [Projets et restauration](docs/parity/PROJECTS.md) · [Téléchargements du navigateur](docs/parity/BROWSER_DOWNLOADS.md) · "
          "[Conversations natives](docs/parity/NATIVE_CHAT.md) · [Terminaux d’agent](docs/parity/AGENT_TERMINALS.md) · [Tableau des tâches](docs/parity/TASK_BOARD.md) · [Comparaisons visuelles](docs/parity/VISUAL_ACCEPTANCE.md)", "",
          "Le taux par domaine compte les scénarios inventoriés qui ont passé la comparaison Vue/Rust. Le périmètre peut encore grandir.", "",
          "| Domaine | Scénarios inventoriés | Implémentations confirmées | Comparaisons validées | Critère à couvrir |",
          "|---|---:|---:|---:|---|"]
for d in plan["domains"]:
    scenarios = [s for s in plan["scenarios"] if s["domain"] == d["id"]]
    total = len(scenarios)
    implemented = sum(s["implementation_complete"] for s in scenarios)
    verified = sum(s["parity_verified"] for s in scenarios)
    rate = f"{verified}/{total} ({verified / total:.0%})" if total else "À inventorier"
    lines.append(f"| {d['area']} | {total} | {implemented if total else '—'} | {rate} | {d['acceptance']} |")
lines += ["", "## Suivi par scénario", "",
          "| Scénario | Parcours | Implémentation complète | Parité vérifiée |",
          "|---|---|---|---|"]
for scenario in plan["scenarios"]:
    implemented = "Oui" if scenario["implementation_complete"] else "À confirmer"
    verified = "Oui" if scenario["parity_verified"] else "À vérifier"
    lines.append(f"| [{scenario['id']}]({scenario['source']}) | {scenario['scenario']} | {implemented} | {verified} |")
lines += ["", "Les prochaines publications actualisent le plan, le relevé des cartes et les preuves de validation.", ""]
out = root / "PROGRESSION.md"
page = "\n".join(lines)
if "--check" in sys.argv:
    if out.read_text(encoding="utf-8") != page:
        sys.exit("Regenerate PROGRESSION.md")
else:
    out.write_text(page, encoding="utf-8")
