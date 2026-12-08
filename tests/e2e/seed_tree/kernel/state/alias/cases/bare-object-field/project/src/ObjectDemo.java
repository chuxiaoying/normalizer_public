import normalizer.intrinsics.N;

class Item { @N.Nullable Object value = "old"; }

class ObjectDemo {
    static int run(int x) {
        Item item = new Item();
        Item alias = item;
        item.value = null;
        return alias.value == null ? x + 1 : x;
    }
}
