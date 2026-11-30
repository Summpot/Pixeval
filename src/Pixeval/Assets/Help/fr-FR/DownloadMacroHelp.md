# Composer un chemin de téléchargement

Le modèle détermine le nom du fichier et ses sous-dossiers. Dans les réglages de téléchargement, vérifiez l’aperçu du chemin pour chaque type d’œuvre avant d’enregistrer le modèle.

## Nommer les fichiers

`@{id}` insère l’identifiant de l’œuvre. `@{ext}` insère son extension sans le point. Ainsi, `@{id}.@{ext}` produit `12345.jpg` pour une illustration JPEG dont l’identifiant est 12345.

Utilisez une barre oblique pour créer un sous-dossier. Avec `@{publish_time:yyyy-MM-dd}/@{id}.@{ext}`, une œuvre publiée le 7 avril 2024 est classée sous `2024-04-07/`.

## Distinguer les pages et les séries

Une condition s’écrit `@{condition?oui:non}`. Les deux branches peuvent contenir du texte ou d’autres macros. Une branche vide n’ajoute rien au chemin.

- `@{id}@{is_pic_set?p@{pic_set_index}:}.@{ext}` ajoute le numéro de page pour les œuvres à plusieurs images. Pour une illustration seule, seul l’identifiant précède le point.
- `@{is_novel?Romans:Images}/@{id}.@{ext}` sépare les romans des images.
- Dans la branche positive de `is_series`, `@{series_id}` et `@{series_title}` donnent l’identifiant et le titre de la série. De même, utilisez `@{group_id}` dans la branche positive de la condition du groupe d’abonnement.

Gardez `@{ext}` dans le nom du fichier et `@{pic_set_index}` dans la branche positive de `is_pic_set` du même nom. Pour aligner les numéros de page sur trois chiffres, utilisez `@{pic_set_index:000}` dans cette branche. Évitez les caractères réservés aux chemins dans les valeurs de format.
