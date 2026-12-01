"""Synthetic API responses for the full Android fixture; IDs and credentials are test-only."""


def responses(composer_id=72):
    api = "app-api.pixiv.net"
    routes = []

    def add(name, method, path, replies, *, query=None, form=None, host=api):
        routes.append(
            {
                "name": name,
                "method": method,
                "host": host,
                "path": path,
                "query": query or {},
                "form": form or {},
                "replies": replies,
            }
        )

    user = {"id": 43, "name": "Fixture Artist", "account": "fixture-artist", "comment": "Sea and sky. " * 12}
    author = {"id": 42, "name": "Fixture Reader", "account": "fixture-reader"}
    token = {
        "access_token": "offline-access",
        "refresh_token": "offline-refresh",
        "expires_in": 3600,
        "user": {**author, "id": "42"},
    }
    add(
        "synthetic-login",
        "POST",
        "/auth/token",
        [(200, token)],
        host="oauth.secure.pixiv.net",
        form={"refresh_token": "offline-refresh"},
    )
    premium = {
        **token,
        "refresh_token": "offline-premium",
        "access_token": "offline-premium-access",
        "user": {**token["user"], "id": "44", "name": "Fixture Premium", "is_premium": True},
    }
    add(
        "premium-login",
        "POST",
        "/auth/token",
        [(200, premium)],
        host="oauth.secure.pixiv.net",
        form={"refresh_token": "offline-premium"},
    )

    def work(i):
        return {
            "id": i,
            "title": f"Fixture work {i}",
            "type": "illust",
            "image_urls": {},
            "user": user,
            "create_date": "2025-01-01T00:00:00Z",
            "width": 400,
            "height": 600,
            "page_count": 1,
        }

    denied = (403, {"error": {"message": "Access restricted", "user_message": "Access restricted"}})
    path = "/v1/illust/recommended"
    add("home-spotlight", "GET", "/v1/spotlight/articles", [(200, {"spotlight_articles": []})])
    add("home-artists", "GET", "/v1/user/recommended", [(200, {"user_previews": []})])
    add("recommend-next", "GET", path, [denied, (200, {"illusts": [work(72)]})], query={"offset": "417"})
    add(
        "recommend",
        "GET",
        path,
        [(200, {"illusts": [work(71)], "next_url": f"https://{api}{path}?offset=417"})],
    )
    add("empty-week", "GET", "/v1/illust/ranking", [(200, {"illusts": []})], query={"mode": "week"})
    for name, endpoint, first in (
        ("rank", "/v1/illust/ranking", 111),
        ("new", "/v1/illust/new", 121),
        ("following", "/v2/illust/follow", 131),
        ("friends", "/v2/illust/mypixiv", 141),
    ):
        add(
            name + "-next",
            "GET",
            endpoint,
            [denied, (200, {"illusts": [work(first + 1)]})],
            query={"offset": "417"},
        )
        add(
            name,
            "GET",
            endpoint,
            [(200, {"illusts": [work(first)], "next_url": f"https://{api}{endpoint}?offset=417"})],
        )
    for i in sorted({71, 72, composer_id}):
        add(
            f"detail-{i}", "GET", "/v1/illust/detail", [(200, {"illust": work(i)})], query={"illust_id": str(i)}
        )
    add(
        "artist",
        "GET",
        "/v2/user/detail",
        [(200, {"user": user, "profile": {"total_illusts": 2}})],
        query={"user_id": "43"},
    )
    add(
        "own-profile",
        "GET",
        "/v2/user/detail",
        [(200, {"user": author, "profile": {"total_novels": 2}})],
        query={"user_id": "42"},
    )
    add("ai-setting", "GET", "/v1/user/ai-show-settings", [(200, {"show_ai": True}), (200, {"show_ai": False})])
    add(
        "hide-ai",
        "POST",
        "/v1/user/ai-show-settings/edit",
        [(200, {"show_ai": False})],
        form={"show_ai": "false"},
    )
    add(
        "premium-search",
        "GET",
        "/v1/search/illust",
        [(200, {"illusts": [work(71)]})],
        query={"word": "fox", "sort": "popular_desc"},
    )
    manga = dict(work(73), type="manga", title="Fixture manga 73")
    artists = [
        {"id": 100 + i, "name": f"Search artist {i:02}", "account": f"fixture-{i}"} for i in range(16)
    ] + [user]
    add(
        "user-search",
        "GET",
        "/v1/search/user",
        [(200, {"user_previews": [{"user": artist, "illusts": [], "novels": []} for artist in artists]})],
        query={"word": "sea"},
    )
    add(
        "posted-manga",
        "GET",
        "/v1/user/illusts",
        [(200, {"illusts": [manga]})],
        query={"user_id": "43", "type": "manga"},
    )
    add("manga-detail", "GET", "/v1/illust/detail", [(200, {"illust": manga})], query={"illust_id": "73"})
    add(
        "bookmarks",
        "GET",
        "/v2/illust/bookmark/detail",
        [(200, {"bookmark_detail": {"is_bookmarked": False, "tags": [], "restrict": "public"}})],
    )
    for novel_id, neighbour in ((81, 82), (82, 81)):
        title = f"Book {novel_id}"
        novel = {
            "id": novel_id,
            "title": title,
            "user": user,
            "image_urls": {},
            "create_date": "2025-01-01T00:00:00Z",
        }
        add(
            f"novel-{novel_id}",
            "GET",
            "/v2/novel/detail",
            [(200, {"novel": novel})],
            query={"novel_id": str(novel_id)},
        )
        content = {
            "id": novel_id,
            "title": title,
            "text": "First chapter[newpage]Second chapter[newpage]Third chapter",
            "seriesNavigation": {
                "nextNovel" if novel_id == 81 else "prevNovel": {
                    "id": neighbour,
                    "title": f"Book {neighbour}",
                    "viewable": True,
                }
            },
        }
        if novel_id == 82:
            content["marker"] = {"page": 1}
        add(
            f"text-{novel_id}",
            "GET",
            "/webview/v2/novel",
            [(200, {"novel": content})],
            query={"id": str(novel_id)},
        )
        if novel_id == 81:
            add(
                "marker-list",
                "GET",
                "/v2/novel/markers",
                [(200, {"marked_novels": [{"novel": novel, "novel_marker": {"page": 2}}]})],
            )
    add("save-third-page", "POST", "/v1/novel/marker/add", [(200, {})], form={"novel_id": "81", "page": "3"})

    def comment(i, text, owner, replies=False):
        return {"id": i, "comment": text, "date": "2025-01-01T00:00:00Z", "user": owner, "has_replies": replies}

    thread = "/v3/illust/comments"
    replies = "/v2/illust/comment/replies"
    add(
        "root-next",
        "GET",
        thread,
        [(200, {"comments": [comment(103, "Own comment", author)]})],
        query={"illust_id": "71", "offset": "37"},
    )
    add(
        "root",
        "GET",
        thread,
        [
            (
                200,
                {
                    "comments": [comment(101, "Public thread", user, True)],
                    "next_url": f"https://{api}{thread}?offset=37",
                },
            )
        ],
        query={"illust_id": "71"},
    )
    add(
        "reply-next",
        "GET",
        replies,
        [(200, {"comments": [comment(202, "Final reply", user)]})],
        query={"comment_id": "101", "offset": "54"},
    )
    add(
        "reply",
        "GET",
        replies,
        [
            (
                200,
                {
                    "comments": [comment(201, "First reply", author)],
                    "next_url": f"https://{api}{replies}?offset=54",
                },
            )
        ],
        query={"comment_id": "101"},
    )
    add("delete-own", "POST", "/v1/illust/comment/delete", [denied, (200, {})], form={"comment_id": "103"})
    text_row = comment(301, "Sea(normal)", author)
    stamp_row = dict(comment(302, "", author), stamp={"stamp_id": 301})
    add(
        "composer-root",
        "GET",
        thread,
        [(200, {"comments": items}) for items in ([], [text_row], [stamp_row, text_row])],
        query={"illust_id": str(composer_id)},
    )
    add(
        "post-text-emoji",
        "POST",
        "/v1/illust/comment/add",
        [(200, {"comment": text_row})],
        form={"illust_id": str(composer_id), "comment": "Sea(normal)"},
    )
    add(
        "post-stamp",
        "POST",
        "/v1/illust/comment/add",
        [(200, {"comment": stamp_row})],
        form={"illust_id": str(composer_id), "stamp_id": "301"},
    )
    match = {
        "header": {"similarity": "96.25", "index_id": 9},
        "data": {
            "ext_urls": ["https://danbooru.donmai.us/posts/543"],
            "danbooru_id": 543,
            "creator": "Fixture Artist",
        },
    }
    add(
        "image-search",
        "POST",
        "/search.php",
        [
            (429, {}),
            (200, {"header": {"status": 0}, "results": []}),
            (200, {"header": {"status": 0}, "results": [match]}),
        ],
        host="saucenao.com",
        query={"api_key": "offline-fixture"},
    )
    add(
        "image-source",
        "GET",
        "/posts/543.json",
        [
            (404, {}),
            (
                200,
                {
                    "id": 543,
                    "tag_string_artist": "fixture_artist",
                    "tag_string_general": "sea sky",
                    "file_url": "https://example.invalid/fixture.png",
                    "image_width": 40,
                    "image_height": 24,
                },
            ),
        ],
        host="danbooru.donmai.us",
    )
    return routes
