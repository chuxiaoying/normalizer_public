interface Parent { int adjust(int input); default int read(int input) { return Holder.INSTANCE.adjust(input); } }
interface Child extends Parent {}
class Impl implements Child { public int adjust(int input) { return input * 2; } }
class Billing {
    static int chargeClosed(int value) {
        Child ref = new Impl(); return ref.read(value);
    }
}

class Holder {
    static final SourceOffset INSTANCE = new SourceOffset();
}
class SourceOffset {
    int adjust(int input) { return input + 7; }
}
