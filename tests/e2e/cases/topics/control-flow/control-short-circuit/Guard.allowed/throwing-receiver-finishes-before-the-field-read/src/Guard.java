class Stop extends RuntimeException {}
class Box { int amount; }
class Guard {
    static Box box() { throw new Stop(); }
    static int allowed() {
        try {
            return box().amount;
        } catch (Stop ignored) {
            return 19;
        }
    }
}
