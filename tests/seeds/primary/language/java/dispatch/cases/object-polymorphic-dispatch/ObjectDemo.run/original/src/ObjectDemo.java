class Item { int value; }

class ObjectDemo {
    static int run(int x) {
        Item item = new Item();
        item.value = x;
        return item.value;
    }
}
