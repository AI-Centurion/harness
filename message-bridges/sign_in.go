package main

import (
	"errors"
	"fmt"

	"maunium.net/go/mautrix/bridgev2"
)

// startSignIn links an account with its cookies. A sign-in that needs more than the cookies ends the program.
func (p *program) startSignIn(cookies map[string]string) error {
	process, err := p.beginCookieSignIn()
	if err != nil {
		return err
	}
	step, err := process.SubmitCookies(p.context(), cookies)
	if err != nil {
		return err
	}
	if step.Type != bridgev2.LoginStepTypeComplete {
		stop(fmt.Sprintf("Signing in needs a step Harness does not know: %s", step.StepID))
	}
	emitLinked()
	return nil
}

// beginCookieSignIn starts the bridge's cookie sign-in for the user.
func (p *program) beginCookieSignIn() (bridgev2.LoginProcessCookies, error) {
	user, err := p.bridge.GetUserByMXID(p.context(), userAddress)
	if err != nil {
		return nil, err
	}
	if p.signIn, err = p.bridge.Network.CreateLogin(p.context(), user, p.cookieSignIn); err != nil {
		return nil, err
	}
	if _, err = p.signIn.Start(p.context()); err != nil {
		return nil, err
	}
	process, ok := p.signIn.(bridgev2.LoginProcessCookies)
	if !ok {
		return nil, errors.New("this sign-in does not take cookies")
	}
	return process, nil
}
