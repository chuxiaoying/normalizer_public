class Pair<X, Y> {
    final X first;
    final Y second;

    Pair(X x, Y y) {
        this.first = x;
        this.second = y;
    }
}

class TicketCode {
    static String readValid(int value) {
        Pair<String, String> pair = new Pair<String, String>("left", "right");
        pair.first = "changed";
        return pair.first;
    }
}
