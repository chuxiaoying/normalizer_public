class Pricing {
    int standard() { return 12; }
}
class InstanceEntry extends Pricing {
    static final InstanceEntry INSTANCE = new InstanceEntry();

    int add(boolean expedited) {
        return expedited ? standard() + 7 : standard();
    }
}
