package main

import (
	"slices"
	"testing"

	"maunium.net/go/mautrix/bridgev2"
)

func TestInstagramOffersItsCookieSignIn(t *testing.T) {
	t.Parallel()
	s, err := newService("instagram")
	if err != nil {
		t.Fatal(err)
	}
	if !slices.ContainsFunc(s.network.GetLoginFlows(), func(f bridgev2.LoginFlow) bool { return f.ID == s.cookieSignIn }) {
		t.Errorf("Instagram has no sign-in named %q", s.cookieSignIn)
	}
}

func TestGoogleMessagesIsNoLongerHere(t *testing.T) {
	t.Parallel()
	if _, err := newService("google_messages"); err == nil {
		t.Error("google_messages was accepted; the Rust program in google-messages/ runs it")
	}
}

func TestUnknownServiceIsRefused(t *testing.T) {
	t.Parallel()
	if _, err := newService("telegraph"); err == nil {
		t.Error("an unknown service was accepted")
	}
}
