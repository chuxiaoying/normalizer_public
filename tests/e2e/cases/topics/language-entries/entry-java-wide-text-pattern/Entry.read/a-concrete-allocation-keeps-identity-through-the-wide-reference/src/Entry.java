class Entry {
    static boolean read(int value) {
        return load(value) instanceof Object;
    }

    static Object load(int value) {
        return new Item(value);
    }
}

class Item {
    final int key;
    Item(int key) { this.key = key; }
}
