import normalizer.intrinsics.N;

class String {
    int code;
}

class Profile {
    String handle;
}

class ProfileService {
    @N.External
    private final ProfileClient client;

    ProfileService(ProfileClient client) {
        this.client = client;
    }

    Profile load(int accountId) {
        return client.fetch(accountId);
    }
}

class ProfileClient {
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
