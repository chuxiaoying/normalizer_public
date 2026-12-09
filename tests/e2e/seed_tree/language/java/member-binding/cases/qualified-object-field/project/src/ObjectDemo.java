class Item { java.lang.Object value; }
class Marker {}

class ObjectDemo {
    static int run(int x) {
        Item item = new Item();
        item.value = new Marker();
        int before = item.value != null ? x : 0;
        item.value = null;
        return item.value == null ? before : 0;
    }
}
