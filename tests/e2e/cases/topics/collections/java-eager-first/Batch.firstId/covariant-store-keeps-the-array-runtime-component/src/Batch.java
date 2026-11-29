interface Arrival { int itemId(); }
class Row implements Arrival { final int itemId; Row(int id) { this.itemId = id; } public int itemId() { return itemId; } }
class Placeholder implements Arrival { final int itemId; Placeholder(int id) { this.itemId = id; } public int itemId() { return itemId; } }
class Batch {
    static int firstId(Row[] rows) {
        if (rows.length == 0) return 0;
        Arrival[] view = rows;
        try {
            view[0] = new Placeholder(37);
            return 99;
        } catch (RuntimeException wrongComponent) {
            return view.length;
        }
    }
}
