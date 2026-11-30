class Pair<X, Y> {
    X first;
    final Y second;

    Pair(X first, Y second) {
        this.first = first;
        this.second = second;
    }
}

class TicketCode {
    static String readValid(int value) {
        Pair<String, String> pair = new Pair<String, String>("left", "right");
        pair.first = "changed";
        return pair.first + pair.second;
    }
}
