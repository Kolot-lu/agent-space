class Store:
    """In-memory item store."""

    def __init__(self):
        self.items = {}

    def get(self, name):
        """Returns a stored item."""
        return self.items.get(name)


def open_store():
    """Opens an empty store."""
    return Store()
