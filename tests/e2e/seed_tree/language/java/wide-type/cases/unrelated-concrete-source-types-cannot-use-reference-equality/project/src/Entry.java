class Left {}
class Right {}
class Entry {
    static boolean run() {
        Left first = new Left();
        Right second = new Right();
        return first == second;
    }
}
