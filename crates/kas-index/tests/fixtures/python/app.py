from store import open_store


def find_item(name):
    """Looks up an item by name."""
    return open_store().get(name)
