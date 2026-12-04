class Item { int value; }

class FieldDemo {
    static int run(int x) {
        Item item = new Item();
        item.value = x;
        return item.value;
    }
}
