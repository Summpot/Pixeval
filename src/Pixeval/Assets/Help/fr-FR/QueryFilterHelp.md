# Syntaxe des filtres

Pour retrouver des œuvres dans une liste, combinez le titre, les tags, l’auteur ou les propriétés de publication. Par exemple, `#paysage -ai` conserve les œuvres portant un tag qui contient « paysage » et écarte les œuvres signalées comme générées par IA.

| Expression | Œuvres retenues |
| --- | --- |
| `soleil` | Le titre contient « soleil ». |
| `#mer$` | Un tag correspond exactement à « mer ». |
| `@"Alice Martin$"` | Le nom de l’auteur correspond exactement à « Alice Martin ». |
| `l:100-500` | Le nombre d’ajouts aux favoris est compris entre 100 et 500, bornes incluses. |
| `r:1/2-1.5` | Le rapport largeur/hauteur est compris entre 0,5 et 1,5. Ce critère concerne les images. |
| `s:2024-01-01 e:2024-12-31` | La date de publication appartient à l’année 2024. |

## Texte et intervalles

Entourez de guillemets une valeur contenant des espaces ou des signes réservés, comme `"ciel #1"`. Pour une correspondance exacte, ajoutez `$` à la fin de la valeur, à l’intérieur des guillemets s’il y en a.

Une borne peut rester ouverte. Ainsi, `l:100-` signifie « au moins 100 » et `l:-50` signifie « au plus 50 ». Pour un rapport, saisissez une fraction ou un nombre décimal avec un point. Une date s’écrit avec des tirets ou des points. Sans année, `s:04-01` commence au 1er avril de l’année en cours.

## Conditions et groupes

Le signe `+` exige une propriété et le signe `-` l’exclut. Les propriétés comprennent `ai` (IA), `gif` (animation), `r18` (contenu réservé aux adultes, R18G compris) et `r18g` (R18G).

Les conditions juxtaposées doivent toutes être remplies. Avec `(or #mer #lac) -gif`, un tag contenant « mer » ou « lac » suffit, et les animations sont exclues. Utilisez `(and …)` pour exiger toutes les conditions d’un groupe et `!` devant une expression pour l’inverser. Ces groupes peuvent être imbriqués.
