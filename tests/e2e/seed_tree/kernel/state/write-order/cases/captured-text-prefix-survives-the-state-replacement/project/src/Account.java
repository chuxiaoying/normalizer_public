import normalizer.intrinsics.N;

class Account {
    @N.EntryState String label;
    String read(String suffix) {
        String atEntry = label;
        label = suffix;
        return atEntry + suffix;
    }
}
class Beans {
    static final Account ENTRY = new Account();
}
