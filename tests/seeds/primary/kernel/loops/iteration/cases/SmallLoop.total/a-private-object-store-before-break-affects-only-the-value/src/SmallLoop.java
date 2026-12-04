class LocalBox { int value; }
class SmallLoop {
    static int total(boolean change, int before, int next) {
        LocalBox box = new LocalBox();
        box.value = before;
        while (change) { box.value = next; break; }
        return box.value;
    }
}
