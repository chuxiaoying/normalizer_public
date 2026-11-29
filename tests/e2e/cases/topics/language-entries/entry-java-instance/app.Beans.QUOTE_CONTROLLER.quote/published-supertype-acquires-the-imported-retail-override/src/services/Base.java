package services;

public class Base {
    public Base() {}

    public int quote(boolean bulk) {
        return bulk ? 8 : 4;
    }
}
