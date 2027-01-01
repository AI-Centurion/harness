package main

import (
	"context"
	"errors"
	"fmt"
	"os"

	"maunium.net/go/mautrix/bridgev2"
)

// startSignIn links an account: with its cookies, or by showing a QR code. The script, if any, is a check to run on
// Google's page first.
func (p *program) startSignIn(method string, cookies map[string]string) (script string, err error) {
	user, err := p.bridge.GetUserByMXID(p.context(), userAddress)
	if err != nil {
		return "", err
	}
	if p.signIn, err = p.bridge.Network.CreateLogin(p.context(), user, method); err != nil {
		return "", err
	}
	step, err := p.signIn.Start(p.context())
	if err != nil {
		return "", err
	}
	if step.Type == bridgev2.LoginStepTypeCookies {
		return p.submitSignIn(cookies)
	}
	go p.finishSignIn(step)
	return "", nil
}

func (p *program) submitSignIn(values map[string]string) (script string, err error) {
	process, ok := p.signIn.(bridgev2.LoginProcessCookies)
	if !ok {
		return "", errors.New("no sign-in has started")
	}
	step, err := process.SubmitCookies(p.context(), values)
	if err != nil {
		return "", err
	}
	if step.Type == bridgev2.LoginStepTypeCookies {
		return step.CookiesParams.ExtractJS, nil
	}
	go p.finishSignIn(step)
	return "", nil
}

// finishSignIn shows each code or emoji until the phone accepts one.
func (p *program) finishSignIn(step *bridgev2.LoginStep) {
	for step.Type == bridgev2.LoginStepTypeDisplayAndWait {
		show := harnessEvent{Type: "state", State: "linking"}
		if step.DisplayAndWaitParams.Type == bridgev2.LoginDisplayTypeEmoji {
			show.Emoji = step.DisplayAndWaitParams.Data
		} else {
			show.Code = step.DisplayAndWaitParams.Data
		}
		emit(show)
		next, err := p.signIn.(bridgev2.LoginProcessDisplayAndWait).Wait(p.context())
		if errors.Is(err, context.Canceled) {
			stop("")
		} else if err != nil {
			fmt.Fprintln(os.Stderr, "sign-in failed:", err)
			stop(readable(err))
		}
		step = next
	}
	if step.Type != bridgev2.LoginStepTypeComplete {
		stop(fmt.Sprintf("Signing in needs a step Harness does not know: %s", step.StepID))
	}
	emitLinked()
}
