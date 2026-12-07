class Box { int amount; Box(int value) { amount = value + 1; } }

class GenAnnotated {
    static int run(int x) {
        Box box = new Box(x);
        return box.amount;
    }
}
